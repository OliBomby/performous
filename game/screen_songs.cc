#include "screen_songs.hh"

#include "audio.hh"
#include "configuration.hh"
#include "database.hh"
#include "hiscore.hh"
#include "i18n.hh"
#include "platform.hh"
#include "screen_sing.hh"
#include "screen_playlist.hh"
#include "songs.hh"
#include "theme.hh"
#include "util.hh"
#include "playlist.hh"
#include "graphic/video_driver.hh"

#include "aubio/aubio.h"

#include <iostream>
#include <iomanip>
#include <mutex>
#include <sstream>

static const double IDLE_TIMEOUT = 35.0; // seconds

ScreenSongs::ScreenSongs(Game &game, std::string const& name, Audio& audio, Songs& songs, Database& database):
  Screen(game, name), m_audio(audio), m_songs(songs), m_database(database)
{
	m_songs.setAnimMargins(5.0, 5.0);
	// Using AnimValues as a simple timers counting seconds
	m_clock.setTarget(getInf());
	m_idleTimer.setTarget(getInf());
}

void ScreenSongs::enter() {
	m_menu.close();
	m_songs.setFilter(m_search.text);
	m_audio.fadeout(getGame());
	m_picker = browser::screen();
	reloadGL();
}

void ScreenSongs::reloadGL() {
	theme = std::make_unique<ThemeSongs>();
	m_menuTheme = std::make_unique<ThemeInstrumentMenu>();
	m_songbg_default = std::make_unique<Texture>(findFile("songs_bg_default.svg"));
	m_songbg_ground = std::make_unique<Texture>(findFile("songs_bg_ground.svg"));
	m_singCover = std::make_unique<Texture>(findFile("no_cover.svg"));
	m_instrumentCover = std::make_unique<Texture>(findFile("instrument_cover.svg"));
	m_bandCover = std::make_unique<Texture>(findFile("band_cover.svg"));
	m_danceCover = std::make_unique<Texture>(findFile("dance_cover.svg"));
	m_instrumentList = std::make_unique<Texture>(findFile("instruments.svg"));
}

void ScreenSongs::exit() {
	m_covers.clear();
	m_menu.clear();
	m_menuTheme.reset();
	m_singCover.reset();
	m_instrumentCover.reset();
	m_danceCover.reset();
	m_bandCover.reset();
	m_instrumentList.reset();
	theme.reset();
	m_video.reset();
	m_songbg.reset();
	m_songbg_default.reset();
	m_songbg_ground.reset();
	m_playing.clear();
}

namespace {
	browser::Button pickerButton(input::NavButton button) {
		using browser::Button;
		switch (button) {
			case input::NavButton::START: return Button::Start;
			case input::NavButton::CANCEL: return Button::Cancel;
			case input::NavButton::PAUSE: return Button::Pause;
			case input::NavButton::HOME: return Button::Home;
			case input::NavButton::END: return Button::End;
			case input::NavButton::MOREUP: return Button::PageUp;
			case input::NavButton::MOREDOWN: return Button::PageDown;
			default: return Button::Other;
		}
	}

	browser::Axis pickerAxis(input::NavMenu menu) {
		using browser::Axis;
		switch (menu) {
			case input::NavMenu::A_PREV: return Axis::PrevA;
			case input::NavMenu::A_NEXT: return Axis::NextA;
			case input::NavMenu::B_PREV: return Axis::PrevB;
			case input::NavMenu::B_NEXT: return Axis::NextB;
			default: return Axis::Other;
		}
	}
}

void ScreenSongs::manageEvent(input::NavEvent const& event) {
	using browser::Action;
	m_idleTimer.setValue(0.0);
	auto command = m_picker.handle(pickerButton(event.button), pickerAxis(event.menu),
		{m_menu.isOpen(), m_songs.empty(), !m_search.text.empty(), m_songs.typeNum() != 0,
		 getGame().getCurrentPlayList().isEmpty()});
	switch (command.action) {
		case Action::Idle: break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::MenuMove: m_menu.move(command.amount); break;
		case Action::MenuAction: m_menu.action(getGame()); break;
		case Action::Select: m_songs.setToTarget(command.amount); break;
		case Action::Advance: m_songs.advance(command.amount); break;
		case Action::Sort: m_songs.sortChange(getGame(), static_cast<Songs::SortChange>(command.amount)); break;
		case Action::Filter: m_songs.typeChange(static_cast<Songs::SortChange>(command.amount)); break;
		case Action::Seek: m_audio.seek(command.amount); break;
		case Action::Play: if (addSong()) sing(); break;
		case Action::Queue: addSong(); break;
		case Action::Playlist: createPlaylistMenu(); m_menu.open(); break;
		case Action::ClearSearch: m_search.text.clear(); m_songs.setFilter(m_search.text); break;
		case Action::Intro: getGame().activateScreen("Intro"); break;
	}
}

void ScreenSongs::manageEvent(SDL_Event event) {
	// Handle less common, keyboard only keys
	if (event.type == SDL_TEXTINPUT) {
		m_search += event.text.text;
		m_songs.setFilter(m_search.text);
	}
	else if (event.type == SDL_KEYDOWN) {
		SDL_Keysym keysym = event.key.keysym;
		int key = keysym.scancode;
		std::uint16_t mod = event.key.keysym.mod;
		if (key == SDL_SCANCODE_F4) m_picker.jukebox = !m_picker.jukebox;
		else if (key == SDL_SCANCODE_BACKSPACE) {
			m_search.backspace();
			m_songs.setFilter(m_search.text);
		}
		else if (!m_picker.jukebox) {
			if (key == SDL_SCANCODE_R && mod & Platform::shortcutModifier()) {
				m_songs.reload();
				m_songs.setFilter(m_search.text);
				}
			// Shortcut keys for accessing different type filter modes.
			if (key == SDL_SCANCODE_TAB) m_songs.sortChange(getGame(), Songs::SortChange::FORWARD);
			if (key == SDL_SCANCODE_F5) m_songs.typeCycle(2);
			if (key == SDL_SCANCODE_F6) m_songs.typeCycle(3);
			if (key == SDL_SCANCODE_F7) m_songs.typeCycle(4);
			if (key == SDL_SCANCODE_F8) m_songs.typeCycle(1);
		}
	}
	if (m_songs.empty()) m_picker.jukebox = false;
}

void ScreenSongs::update() {
	getGame().showLogo(!m_picker.jukebox);
	if (m_idleTimer.get() < 0.3) return;  // Only update when the user gives us a break
	m_songs.update(); // Poll for new songs
	bool songChange = false;  // Do we need to switch songs?
	// Automatic song browsing
	if (!m_audio.isPaused() && m_idleTimer.get() > 1.0) {
		// If playback has ended or hasn't started
		if (!m_audio.isPlaying() || m_audio.getPosition() > m_audio.getLength()) {
			songChange = true;  // Force reload even if the music happens to stay the same
		}
		// If the above, or if in regular mode and idle too long, advance to next song
		if (songChange || (!m_picker.jukebox && m_idleTimer.get() > IDLE_TIMEOUT)) {
			m_songs.advance(1);
			m_idleTimer.setValue(0.0);
		}
	}
	// Check out if the music has changed
	std::shared_ptr<Song> song = m_songs.currentPtr();
	Song::MusicFiles music;
	if (song) music = song->music;
	if (m_playing != music) songChange = true;
	// Switch songs if needed, only when the user is not browsing for a moment
	if (!songChange) return;
	ScreenSongs::previewBeatsBuffer.reset(new_fvec(1));
	{
	std::lock_guard<std::recursive_mutex> l(Audio::aubio_mutex);
	Audio::aubioTempo.reset(new_aubio_tempo("default", Audio::aubio_win_size, Audio::aubio_hop_size, static_cast<uint_t>(Audio::getSR())));
	}
	if (song && song->hasControllers()) { song->loadNotes(); } // Needed for BPM info.
	m_playing = music;
	// Clear the old content and load new content if available
	m_songbg.reset(); m_video.reset();
	double pstart = (!m_picker.jukebox && song ? song->getPreviewStart() : 0.0);
	m_audio.playMusic(getGame(), music, true, 1.0, pstart);
	if (song) {
		fs::path const& background = song->background.empty() ? song->cover : song->background;
		if (!background.empty()) try { m_songbg = std::make_unique<Texture>(background); } catch (std::exception const&) {}
		if (!song->video.empty() && config["graphic/video"].b()) m_video = std::make_unique<Video>(song->video, song->videoGap);
	}
}

bool ScreenSongs::addSong() {
	auto& pl = getGame().getCurrentPlayList();
	auto song = m_songs.currentPtr();
	if (!song) return false;
	if (song->loadStatus != Song::LoadStatus::PARSERERROR) {
		pl.addSong(song);
	}
	else {
		getGame().dialog(_("Song load status is error. Please check what's wrong with it."));
	}
	auto size = pl.size();

	return size == 1;
}

void ScreenSongs::sing() {
	ScreenSing& ss = dynamic_cast<ScreenSing&>(*getGame().getScreen("Sing"));
	if (auto next = getGame().getCurrentPlayList().getNext()) {
		ss.setSong(next);
		getGame().activateScreen("Sing");
	}
}

void ScreenSongs::prepare() {
	double time = m_audio.getPosition() - config["audio/video_delay"].f();
	if (m_video) m_video->prepare(time);
}

void ScreenSongs::drawJukebox() {
	auto& window = getGame().getWindow();
	double pos = m_audio.getPosition();
	if (!m_songs.empty() && browser::jukebox_title(pos, m_audio.getLength(), m_songbg || m_video)) {
		Song& song = m_songs.current();
		// Draw the cover
		Texture* cover = nullptr;
		if (!song.cover.empty()) cover = loadTextureFromMap(song.cover);
		if (cover && !cover->empty()) {
			Texture& s = *cover;
			s.dimensions.left(theme->song.dimensions.x1()).top(theme->song.dimensions.y2() + 0.05f).fitInside(0.15f, 0.15f);
			s.draw(window);
		}
		// Format && draw the song information text
		theme->song.draw(window, fmt::format("{}\n{}", song.title, song.artist));
	}
}

void ScreenSongs::drawMultimedia() {
	auto& window = getGame().getWindow();
	if (!m_songs.empty()) {
		Transform ft(window, farTransform());  // 3D effect
		double length = m_audio.getLength();
		double time = clamp(m_audio.getPosition() - config["audio/video_delay"].f(), 0.0, length);
		m_songbg_default->draw(window);   // Default bg
		if (m_songbg.get() && !m_video.get()) {
			if (m_songbg->width() > 512 && m_songbg->dimensions.ar() > 1.1f) {
				// Full screen mode
				float s = static_cast<float>(sin(m_clock.get()) * 0.15 + 1.15);
				Transform sc(window, glmath::scale(glmath::vec3(s, s, s)));
				m_songbg->draw(window);
			} else {
				// Low res texture or cover image, render in tiled mode
				double x = 0.05 * m_clock.get();
				m_songbg->draw(window, m_songbg->dimensions, TexCoords(static_cast<float>(x), 0.0f, static_cast<float>(x + 5.0), 5.0f));
			}
		}
		if (m_video.get()) m_video->render(window, time);
	}
	if (!m_picker.jukebox) {
		m_songbg_ground->draw(window);
		theme->bg.draw(window);
		drawCovers();
	}
}

void ScreenSongs::draw() {
	update();
	drawMultimedia();

	auto hiscore = std::string{};
	std::string songText, orderText;
	// Test if there are no songs
	if (m_songs.empty()) {
		// Format the song information text
		if (!m_search.text.empty()) {
			songText = _("Sorry, no songs match the search!");
			orderText = m_search.text;
		} else if (m_songs.typeNum()) {
			songText = _("Sorry, no songs match the filter!");
			orderText = m_songs.typeDesc();
		} else {
			songText = _("No songs found!");
			orderText = _("Visit performous.org for free songs");
		}
	} else {
		Song& song = m_songs.current();
		// Format the song information text
		songText = fmt::format("{}: {}", song.artist, song.title);
		hiscore = getHighScoreText();
		// Escaped bytes of UTF-8 must be used here for compatibility with Windows (MSVC, mingw)
		char const* VERT_ARROW = "\xe2\x86\x95";  // ↕
		char const* HORIZ_ARROW = "\xe2\x86\x94";  // ↔
		char const* ENTER = "\xe2\x86\xb5";  // ↵
		switch (m_picker.menu) {
		case 1:
			if (!m_search.text.empty()) orderText.append(m_search.text);
			else if (m_songs.typeNum()) orderText.append(m_songs.typeDesc());
			else if (m_songs.sortNum()) orderText.append(m_songs.getSortDescription());
			else fmt::format_to(std::back_inserter(orderText), "{}   {} {}    {} {}", _("<type in to search>"), HORIZ_ARROW, _("songs"), VERT_ARROW, _("options"));
			break;
		case 2: fmt::format_to(std::back_inserter(orderText), "{} {} {}", HORIZ_ARROW, _("sort order: "), m_songs.getSortDescription()); break;
		case 3: fmt::format_to(std::back_inserter(orderText), "{} {} {}", HORIZ_ARROW, _("type filter: "), m_songs.typeDesc()); break;
		case 4: fmt::format_to(std::back_inserter(orderText), "{} {}   {} {}", HORIZ_ARROW, _("hiscores"), ENTER, _("jukebox mode")); break;
		case 0:
			bool empty = getGame().getCurrentPlayList().isEmpty(); 
			orderText = fmt::format(fmt::runtime("{} {}"), ENTER, empty ? _("start a playlist with this song!") : _("open the playlist menu"));
			break;
		}
	}

	if (m_picker.jukebox) drawJukebox();
	else {
		auto& window = getGame().getWindow();
		// Draw song and order texts
		theme->song.draw(window, songText);
		theme->order.draw(window, orderText);
		drawInstruments(Dimensions(1.0f).fixedHeight(0.09f).right(0.45f).screenTop(0.02f));
		theme->hiscores.draw(window, hiscore);
	}
	// Menus on top of everything
	if (m_menu.isOpen()) drawMenu();
}


/**
  * \brief    Renders the Song's high score table of historical player scores.
  *
  * \note     Columns score/player/datestamp are simply tab delimited at this stage, 
  *           newlines between scores.   We rely on the string->bitmap rendering to 
  *           align these into columns later.
  */
std::string ScreenSongs::getHighScoreText() const {
	auto const scores = m_database.queryPerSongHiscore(m_songs.currentPtr());
	auto const datetimeFormat = config["game/datetime_format"].so();
	auto const maxLines = 8;

	// Reorder hiscores by track / score
	std::map<std::string, std::multiset<HiscoreItem>> scoresByTrack;
	for (auto const& hi: scores)
		scoresByTrack[hi.track].insert(hi);

	auto const playerFormatter = [this](std::string& string, auto const& playerId) {
		const auto player = m_database.getPlayers().lookup(playerId);
		fmt::format_to(std::back_inserter(string), "{: <}", player.value_or(fmt::format("Unknown player ID: {}", playerId)));
	};
	auto const timeFormatter = [datetimeFormat](std::string& string, auto const& unixtime) {
		if(unixtime.count()) {
			std::string formatted = timeFormat(unixtime, datetimeFormat);
			std::replace(formatted.begin(), formatted.end(), ' ', '\t');  // time & date display in columns
			fmt::format_to(std::back_inserter(string), " \t{}", formatted);
		}
	};
	std::string ret;
	auto n = 0;
	for (auto const& [track, scores]: scoresByTrack) {
		fmt::format_to(std::back_inserter(ret), "{}:\n", track);  // The part of the song played, e.g: "Vocals"
		// One line for each player score
		for (auto const& score: scores) {
			fmt::format_to(std::back_inserter(ret), "{:>10L}\t", score.score);   // score
			playerFormatter(ret, score.playerid);                                // player name
			timeFormatter(ret, score.unixtime);                                  // date-stamp
			ret.append("\n");
		}
		ret.append("\n");
		if(++n == maxLines) {
			break;
		}
	}

	return ret;
}

void ScreenSongs::drawCovers() {
	auto& window = getGame().getWindow();
	double position = m_songs.currentPosition();
	double idle = m_idleTimer.get();
	double time = 0.0, quarter = 0.0;
	bool controllers = false;
	rust::Slice<double const> beats;
	if (auto song = m_songs.currentPtr(); song && song->music == m_playing) {
		controllers = song->hasControllers();
		if (controllers || !song->beats.empty()) {
			time = m_audio.getPosition() - config["audio/video_delay"].f();
			beats = {song->beats.data(), song->beats.size()};
		} else if (!song->m_bpms.empty()) {
			quarter = song->m_bpms.front().step;
			idle = m_idleTimer.get();
		}
	}
	float beat = browser::pulse(idle, time, beats, controllers, quarter);
	auto selected = m_picker.menu == 1 ? static_cast<std::size_t>(m_songs.currentId()) : m_songs.size();
	auto covers = browser::covers(position, selected, m_songs.size(), virtH(), beat);
	for (std::size_t i = 0; i < covers.count; ++i) {
		auto const& cover = covers.entries[i];
		Texture& s = getCover(*m_songs[cover.index]);
		float c = cover.brightness;
		using namespace glmath;
		Transform trans(window, translate(vec3(cover.x, cover.y, cover.z)) * rotate(cover.angle, vec3(0.0f, 1.0f, 0.0f)));
		ColorTrans c1(window, Color(c, c, c));
		s.dimensions.middle().screenCenter().bottom().fitInside(0.17f, 0.17f);
		// Draw the cover normally
		s.draw(window);
		// Draw the reflection
		Transform transMirror(window, scale(vec3(1.0f, -1.0f, 1.0f)));
		ColorTrans c2(window, Color::alpha(0.4f));
		s.draw(window);
	}
	// Draw the playlist
	auto snapshot = getGame().getCurrentPlayList().snapshot();
	auto const& playlist = *snapshot;
	float c = static_cast<float>(m_picker.menu == 0 /* Playlist */ ? beat : 1.0);
	ColorTrans c1(window, Color(c, c, c));
	for (size_t i = playlist.size() - 1; i < playlist.size(); --i) {
		Texture& s = getCover(*playlist[i]);
		auto cover = browser::queued_cover(i, playlist.size());
		using namespace glmath;
		Transform trans(window, translate(vec3(cover.x, cover.y, cover.z)) * rotate(cover.angle, vec3(0.0f, 1.0f, 0.0f)));
		s.dimensions.middle().screenBottom(-0.06f).fitInside(0.08f, 0.08f);
		s.draw(window);
	}
}

Texture* ScreenSongs::loadTextureFromMap(fs::path path) {
	if(m_covers.find(path) == m_covers.end()) {
		m_covers.insert({ path, std::make_unique<Texture>(path) });
	}
	try {
		return m_covers.at(path).get();
	} catch (std::exception const&) {}
	return nullptr;
}

Texture& ScreenSongs::getCover(Song const& song) {
	Texture* cover = nullptr;
	// Fetch cover image from cache or try loading it
	if (!song.cover.empty()) cover = loadTextureFromMap(song.cover);
	// Fallback to background image as cover if needed
	if (!cover && !song.background.empty()) cover = loadTextureFromMap(song.background);
	// Use empty cover
	if (!cover) {
		if(song.hasDance()) {
			cover = m_danceCover.get();
		} else if(song.hasDrums()) {
			cover = m_bandCover.get();
		} else {
			size_t tracks = song.instrumentTracks.size();
			if (tracks == 0) cover = m_singCover.get();
			else cover = m_instrumentCover.get();
		}
	}
	return *cover;
}

namespace {
	float getIconTex(int i) {
		static int iconcount = 8;
		return static_cast<float>(i-1)/float(iconcount);
	}
	void drawIcon(int i, Dimensions const& dim) {
		glutil::VertexArray va;
		va.texCoord(getIconTex(i), 0.0f).vertex(dim.x1(), dim.y1());
		va.texCoord(getIconTex(i), 1.0f).vertex(dim.x1(), dim.y2());
		va.texCoord(getIconTex(i + 1), 0.0f).vertex(dim.x2(), dim.y1());
		va.texCoord(getIconTex(i + 1), 1.0f).vertex(dim.x2(), dim.y2());
		va.draw();
	}
}

void ScreenSongs::drawInstruments(Dimensions dim) const {
	auto song = m_songs.currentPtr();
	if (!song) return;
	auto const& tracks = song->instrumentTracks;
	auto layout = browser::icons({song->vocalTracks.size(),
		isTrackInside(tracks, TrackName::GUITAR), isTrackInside(tracks, TrackName::GUITAR_COOP),
		isTrackInside(tracks, TrackName::GUITAR_RHYTHM), isTrackInside(tracks, TrackName::BASS),
		song->hasDrums(), song->hasDance()}, dim.x1(), dim.w());
	UseTexture tex(getGame().getWindow(), *m_instrumentList);
	for (std::size_t i = 0; i < layout.count; ++i) {
		auto const& icon = layout.entries[i];
		drawIcon(icon.sprite, dim.left(icon.x));
	}
}

void ScreenSongs::drawMenu() {
	if (m_menu.empty()) return;
	auto& window = getGame().getWindow();
	// Some helper vars
	ThemeInstrumentMenu& th = *m_menuTheme;
	const auto cur = &m_menu.current();
	float w = m_menu.dimensions.w();
	const float txth = th.option_selected.h();
	const float step = txth * 0.85f;
	const float h = static_cast<float>(m_menu.getOptions().size()) * step + step;
	float y = -h * .5f + step;
	float x = -w * .5f + step;
	// Background
	th.bg.dimensions.middle(0).center(0).stretch(w, h);
	th.bg.draw(window);
	// Loop through menu items
	w = 0;
	for (MenuOptions::const_iterator it = m_menu.begin(); it != m_menu.end(); ++it) {
		// Pick the font object
		SvgTxtTheme* txt = &th.option_selected;
		if (cur != &*it)
			txt = &(th.getCachedOption(it->getName()));
		// Set dimensions and draw
		txt->dimensions.middle(x).center(y);
		txt->draw(window, it->getName());
		w = std::max(w, txt->w() + 2 * step); // Calculate the widest entry
		y += step;
	}
	if (cur->getComment() != "") {
		th.comment.dimensions.middle(0).screenBottom(-0.12f);
		th.comment.draw(window, cur->getComment());
	}
	m_menu.dimensions.stretch(w, h);
}

std::unique_ptr<fvec_t, void(*)(fvec_t*)> ScreenSongs::previewBeatsBuffer = std::unique_ptr<fvec_t, void(*)(fvec_t*)>(new_fvec(1), [](fvec_t* p){del_fvec(p);});

void ScreenSongs::createPlaylistMenu() {
	m_menu.clear();
	m_menu.add(MenuOption(_("Play"), "")).call([this]() {
		getGame().getCurrentPlayList().addSong(m_songs.currentPtr());
		m_picker.menu = 1;
		m_menu.close();
		sing();
	});
	m_menu.add(MenuOption(_("Shuffle"), "")).call([this]() {
		getGame().getCurrentPlayList().shuffle();
		m_picker.menu = 1;
		m_menu.close();
	});
	m_menu.add(MenuOption(_("View playlist"), "")).screen("Playlist");
	m_menu.add(MenuOption(_("Clear playlist"), "")).call([this]() {
		getGame().getCurrentPlayList().clear();
		m_picker.menu = 1;
		m_menu.close();
	});
	m_menu.add(MenuOption(_("Back"), "")).call([this]() {
		m_picker.menu = 1;
		m_menu.close();
	});
}
