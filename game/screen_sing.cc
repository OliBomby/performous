#include "screen_sing.hh"

#include "backgrounds.hh"
#include "dancegraph.hh"
#include "database.hh"
#include "engine.hh"
#include "fs.hh"
#include "graphic/glutil.hh"
#include "guitargraph.hh"
#include "i18n.hh"
#include "layout_singer.hh"
#include "analyzer.hh"
#include "menu.hh"
#include "microphones.hh"
#include "platform.hh"
#include "screen_players.hh"
#include "songparserutil.hh"
#include "util.hh"
#include "video.hh"
#include "webcam.hh"
#include "screen_songs.hh"
#include "notegraphscalerfactory.hh"
#include "graphic/video_driver.hh"

#include <fmt/format.h>
#include <algorithm>
#include <iostream>
#include <stdexcept>
#include <cmath>
#include <thread>
#include <utility>

namespace {
	/// Add a flash message about the state of a config item
	void dispInFlash(Game &game, ConfigItem& ci) {
		game.flashMessage(ci.getShortDesc() + ": " + ci.getValue());
	}
}

ScreenSing::ScreenSing(Game &game, std::string const& name, Audio& audio, Database& database, Backgrounds& bgs):
	Screen(game, name), m_audio(audio), m_database(database), m_backgrounds(bgs),
	m_selectedTrack(TrackName::VOCAL_LEAD)
{}

void ScreenSing::enter() {
	m_ready = false;
	keyPressed = false;
	m_DuetTimeout.setValue(10);
	// Initialize webcam
	getGame().loading(_("Initializing webcam..."), 0.1f);
	if (config["graphic/webcam"].b() && Webcam::enabled()) {
		try {
			m_cam = std::make_unique<Webcam>(getGame().getWindow(), config["graphic/webcamid"].ui());
		}
		catch (std::exception& e) {
			SpdLogger::error(LogSystem::WEBCAM, "Exception={}", e.what());
		};
	}
	// Load video
	getGame().loading(_("Loading video..."), 0.2f);
	if (!m_song->video.empty() && config["graphic/video"].b()) {
		m_video = std::make_unique<Video>(m_song->video, m_song->videoGap);
	}
	reloadGL();
	// Load song notes
	getGame().loading(_("Loading song..."), 0.4f);
	try { m_song->loadNotes(false /* don't ignore errors */); }
	catch (std::exception const& e) {
		SpdLogger::warning(LogSystem::SINGING, "Aborting Song: {}", e.what());
		getGame().activateScreen("Songs");
		if (!m_song->b0rked.empty()) getGame().dialog(_("Song contains broken tracks!") + std::string("\n\n") + m_song->b0rked);
		return;
	}
	if (!m_song->b0rked.empty()) getGame().dialog(_("Song contains broken tracks!") + std::string("\n\n") + m_song->b0rked);
	// Startup delay for instruments is longer than for singing only
	double setup_delay = (!m_song->hasControllers() ? -1.0 : -5.0);
	m_audio.pause();
	m_audio.playMusic(getGame(), m_song->music, false, 0.0, setup_delay);
	getGame().loading(_("Loading menu..."), 0.7f);
	{
		m_duet = ConfigItem(static_cast<unsigned short>(0));
		for (size_t player = 0; player < players(); ++player) {
			ConfigItem& vocalTrack = m_vocalTracks[player];
			vocalTrack = ConfigItem(static_cast<unsigned short>(0));
		}
		prepareVoicesMenu();
	}
	getGame().showLogo(false);
	m_ready = true;
	getGame().loading(_("Loading complete"), 1.0f);
}

void ScreenSing::prepareVoicesMenu(unsigned moveSelectionTo) {
		VocalTracks const& tracks = m_song->vocalTracks;
		m_menu.clear();
		m_menu.add(MenuOption(_("Start"), _("Start performing"))).call([this]{ setupVocals(); });

		if (players() > 1) { // Duet toggle
			m_duet.addEnum(_("Duet mode"));
			m_duet.addEnum(_("Normal mode"));
			m_menu.add(MenuOption("", _("Switch between duet and regular singing mode"))).changer(m_duet,"song/duet");
		}
		// Add vocal track selector for each player
		for (size_t player = 0; player < players(); ++player) {
			ConfigItem& vocalTrack = m_vocalTracks[player];
			for (auto const& track: tracks) vocalTrack.addEnum(track.second.name);
			if (tracks.size() > 1) {
				if (player % 2) vocalTrack.selectEnum(m_song->getVocalTrack(SongParserUtil::DUET_P2).name);  // Every other player gets the second track
				else vocalTrack.selectEnum(m_song->getVocalTrack(TrackName::VOCAL_LEAD).name);
			}
			m_menu.add(MenuOption("", _("Change vocal track"))).changer(vocalTrack);
			if (m_duet.ui() == 1) {
				vocalTrack.selectEnum(m_song->getVocalTrack(SongParserUtil::DUET_BOTH).name);
				break; // If duet mode is disabled, the vocal track selection for players beyond the first is ignored anyway.
			}
		}
		m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
		m_menu.select(moveSelectionTo);
		m_menu.open();
		if (tracks.size() <= 1) setupVocals();  // No duet menu
}

void ScreenSing::setupVocals() {
	m_engine.reset();
	m_database.cur.clear();
	if (!m_song->vocalTracks.empty()) {
		m_layout_singer.clear();
		Engine::VocalTrackPtrs selectedTracks;
		auto& analyzers = m_audio.analyzers();
		//size_t players = (analyzers.empty() ? 1 : analyzers.size());  // Always at least 1; should be number of mics
		std::vector<VocalTrack*> shownTracks;  // Tracks to be included in layout_singer (preserve player order, merge duplicates)
		for (size_t player = 0; player < players(); ++player) {
			VocalTrack* vocal = &m_song->getVocalTrack(m_vocalTracks[(m_duet.ui() == 0u ? player : 0u)].ui());
			selectedTracks.push_back(vocal);
			if (std::find(shownTracks.begin(), shownTracks.end(), vocal) == shownTracks.end()) {
				shownTracks.push_back(vocal);
			}
		}

		std::string shownTracksStr;
		for (size_t i = 0; i < shownTracks.size(); ++i) {
			if (!shownTracksStr.empty()) shownTracksStr += ", ";
			shownTracksStr += shownTracks[i]->name;
		}
		SpdLogger::debug(LogSystem::SINGING, "Vocal layout order={} (top-to-bottom)", shownTracksStr);

		//if (shownTracks.size() > 2) throw std::runtime_error("Too many tracks chosen. Only two vocal tracks can be used simultaneously.")
		for (auto const& trk: shownTracks) {
			const auto scaler = NoteGraphScalerFactory(config).create(*trk);
			auto layoutSingerPtr = std::unique_ptr<LayoutSinger>(std::make_unique<LayoutSinger>(*trk, m_database, scaler, theme));
			m_layout_singer.push_back(std::move(layoutSingerPtr));
		}
		// Note: Engine maps tracks with analyzers 1:1. If user doesn't have mics, we still want to have singer layout enabled but without engine...
		if (!analyzers.empty()) m_engine = std::make_unique<Engine>(m_audio, selectedTracks, m_database);
	}
	createPauseMenu();
	if (!m_song->vocalTracks.empty()) {
		auto selected = m_vocalTracks[0].ui();
		bool duet = false;
		if (m_song->hasDuet() && m_duet.ui() == 0) {
			for (size_t i = 1; i < players(); ++i)
				if (m_vocalTracks[i].ui() != selected) duet = true;
		}
		auto const& track = duet ? m_song->getVocalTrack(SongParserUtil::DUET_BOTH) : m_song->getVocalTrack(selected);
		rust::Vec<sing::Span> notes;
		notes.reserve(track.notes.size());
		for (auto const& note: track.notes) notes.push_back({note.begin, note.end});
		m_stage->set_notes(std::move(notes));
	}
	m_audio.pause(false);
}

void ScreenSing::createPauseMenu() {
	auto& game = getGame();

	m_menu.clear();
	m_menu.add(MenuOption(_("Resume"), _("Back to performing!")));
	m_menu.add(MenuOption(_("Restart"), _("Start the song\nfrom the beginning"))).screen("Sing");
	if(!getGame().getCurrentPlayList().isEmpty() || config["game/autoplay"].b()){
		m_menu.add(MenuOption(_("Skip"), _("Skip current song"))).screen("Playlist");
	}
	m_menu.add(MenuOption(_("Abort"), _("Exit to song browser and mark song broken"))).call([&]() {
		m_song->setBroken();
		game.activateScreen("Songs");
	});
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).call([&game]() {
		game.activateScreen("Songs");
	});
	m_menu.close();
}

void ScreenSing::reloadGL() {
	// Load UI graphics
	theme = std::make_shared<ThemeSing>();
	m_menuTheme = std::make_unique<ThemeInstrumentMenu>();
	m_pause_icon = std::make_unique<Texture>(findFile("sing_pause.svg"));
	m_player_icon = std::make_unique<Texture>(findFile("sing_pbox.svg")); // For duet menu
	m_help = std::make_unique<Texture>(findFile("instrumenthelp.svg"));
	m_progress = std::make_unique<ProgressBar>(findFile("sing_progressbg.svg"), findFile("sing_progressfg.svg"), ProgressBar::Mode::HORIZONTAL, 0.01f, 0.01f, true);
	// Load background
	if (!m_song->background.empty()) m_background = std::make_unique<Texture>(m_song->background);
}

void ScreenSing::exit() {
	getGame().controllers.enableEvents(false);
	m_engine.reset();
	m_score_window.reset();
	m_database.cur.clear();
	m_menu.clear();
	m_instruments.clear();
	m_layout_singer.clear();
	m_help.reset();
	m_pause_icon.reset();
	m_player_icon.reset();
	m_cam.reset();
	m_video.reset();
	m_background.reset();
	m_song->dropNotes();
	m_menuTheme.reset();
	theme.reset();
	m_ready = false;
	m_stage->reset();
	m_audio.fadeout(getGame(), 0);
	if (m_audio.isPaused()) m_audio.togglePause();
	getGame().showLogo();
}

/// Manages the instrument drawing
void ScreenSing::instrumentLayout(double time) {
	auto& music = m_song->music;
	m_stage->begin_mix();
	bool mute = config["audio/mute_vocals_track"].b();
	if (!m_song->hasControllers()) {
		if (!music["Instrumental"].empty()) {
			sing::Mix mix{true, !music["Vocals"].empty(), mute, false};
			for (auto name: {"background", "Instrumental", "Vocals"})
				m_audio.streamFade(name, m_stage->stream(mix, name, name).volume);
		}
		return;
	}
	auto& window = getGame().getWindow();
	m_instruments.erase(std::remove_if(m_instruments.begin(), m_instruments.end(),
		[](auto const& i) { return i->dead(); }), m_instruments.end());
	if (!m_instruments.empty()) {
		bool pause = m_menu.isOpen() || std::any_of(m_instruments.begin(), m_instruments.end(),
			[](auto const& i) { return i->menuOpen(); });
		if (pause != m_audio.isPaused()) m_audio.togglePause();
	} else if (time < -0.5) {
		ColorTrans c(window, Color::alpha(sing::help_alpha(time)));
		m_help->draw(window);
	}
	std::size_t index = 0;
	for (auto& instrument: m_instruments) {
		instrument->engine();
		auto lane = sing::lane(index++, m_instruments.size());
		instrument->position(lane.center, lane.width);
		instrument->draw(time);
		m_stage->instrument(instrument->getTrack(), instrument->correctness(), instrument->getWhammy());
	}
	for (auto const& track: music) {
		auto const& name = track.first;
		sing::Mix mix{false, false, mute, music.size() <= 1};
		if (name == "background") mix.instrumental = !music["Instrumental"].empty();
		if (mix.instrumental || name == "Instrumental") mix.vocals = !music["Vocals"].empty();
		auto stream = m_stage->stream(mix, name, _(name.c_str()));
		m_audio.streamFade(name, stream.volume);
		if (stream.apply_bend) m_audio.streamBend(name, stream.bend);
	}
}

void ScreenSing::activateNextScreen()
{
	m_database.addSong(m_song);
	if (m_database.scores.empty() || !m_database.reachedHiscore(m_song)) {
		// if no highscore reached..
		getGame().activateScreen("Playlist");
	}

	// Score window visible -> Enter quits to Players Screen
	if(!config["game/karaoke_mode"].ui()) {
		Screen* s = getGame().getScreen("Players");
		ScreenPlayers* ss = dynamic_cast<ScreenPlayers*> (s);
		assert(ss);
		ss->setSong(m_song);
		getGame().activateScreen("Players");
	} else {
		getGame().activateScreen("Playlist");
	}
}

sing::Playback ScreenSing::playback(double time) const {
	return {time, m_audio.isPaused(), m_audio.isPlaying(), bool(m_score_window), m_menu.isOpen(), config["game/autoplay"].b()};
}

void ScreenSing::grade() {
	if (m_engine) { m_engine->kill(); m_engine->present(); }
	m_score_window = std::make_unique<ScoreWindow>(getGame(), m_instruments, m_database);
}

void ScreenSing::tryJoin(input::SourceId source) {
	auto dev = getGame().controllers.registerDevice(source);
	if (!dev) return;
	auto result = sing::Join::Ignore;
	for (input::Event ev; dev->getEvent(ev);)
		if (ev.pressed()) result = sing::join(dev->type, to_underlying(ev.button.id), result);
	if (result == sing::Join::Hint) {
		bool keys = source.isKeyboard();
		std::string msg;
		if (dev->type == input::DevType::DANCEPAD) msg = keys ? _("Press UP to join dance!") : _("Step UP to join!");
		else if (dev->type == input::DevType::GUITAR) msg = keys ? _("Press 1 to join guitar!") : _("Press GREEN to join!");
		else msg = keys ? _("Press SPACE to join drums!") : _("KICK to join!");
		getGame().flashMessage(msg, 0.0f, 0.1f, 0.1f);
	} else if (result == sing::Join::Accept) {
		if (dev->type == input::DevType::DANCEPAD)
			m_instruments.push_back(std::make_unique<DanceGraph>(getGame(), m_audio, *m_song, dev));
		else
			m_instruments.push_back(std::make_unique<GuitarGraph>(getGame(), m_audio, *m_song, dev, m_instruments.size()));
	}
}

void ScreenSing::manageEvent(input::NavEvent const& event) {
	if (!m_ready) return;
	keyPressed = true;
	m_quitTimer.setValue(config["game/results_timeout"].ui());
	auto state = playback(m_audio.getPosition());
	sing::Tracks tracks{m_song->hasDance(), m_song->hasGuitars(), m_song->hasDrums()};
	bool participant = tracks.participates(event.devType);
	bool change = state.menu && !m_menu.empty() && m_menu.current().type == MenuOption::Type::CHANGE_VALUE;
	auto command = m_stage->navigation(state, event.button, participant, change);

	using Cmd = sing::Command;
	switch (command) {
		case Cmd::Fade: m_audio.fadeoutCurrent(); return;
		case Cmd::Advance: activateNextScreen(); return;
		case Cmd::Last: m_menu.moveToLast(); return;
		case Cmd::Songs: getGame().activateScreen("Songs"); return;
		case Cmd::Playlist: getGame().activateScreen("Playlist"); return;
		default: break;
	}
	if (!state.results && event.repeat == 0 && participant) tryJoin(event.source);
	switch (command) {
		case Cmd::Open: m_menu.open(); m_audio.togglePause(); return;
		case Cmd::Previous: m_menu.move(-1); return;
		case Cmd::Next: m_menu.move(1); return;
		case Cmd::Select:
		case Cmd::Decrease: {
			if (m_menu.empty()) return;
			auto option = m_menu.current().getVirtName();
			m_menu.action(getGame(), command == Cmd::Decrease ? -1 : 1);
			if (option == "song/duet") prepareVoicesMenu(m_menu.curIndex());
			if (!m_menu.isOpen() && m_audio.isPaused()) m_audio.togglePause();
			return;
		}
		case Cmd::Start: break;
		default: return;
	}
	if (!m_instruments.empty() || m_layout_singer.empty()) return;
	auto status = m_stage->phase(state.time, state.menu);
	if (status == sing::Phase::Finished) grade();
	else if (status == sing::Phase::Break) {
		std::vector<double> starts;
		for (auto const& singer: m_layout_singer) starts.push_back(singer->lyrics_begin());
		double delta = sing::skip(state.time, {starts.data(), starts.size()});
		if (std::isfinite(delta)) m_audio.seek(delta);
	}
}

void ScreenSing::manageEvent(SDL_Event event) {
	if (!m_ready) return;
	keyPressed = true;
	if (m_score_window || m_menu.isOpen() || event.type != SDL_KEYDOWN) return;
	for (auto& i: m_instruments) if (!i->menuOpen()) return;
	auto const& key = event.key.keysym;
	if (!(key.mod & Platform::shortcutModifier())) return;
	using Key = sing::Shortcut;
	auto cmd = sing::shortcut(key.scancode, key.mod & KMOD_SHIFT, m_song->hasDance());
	auto& game = getGame();
	switch (cmd) {
		case Key::Ignore: return;
		case Key::Suppress:
			m_audio.toggleCenterChannelSuppressor();
			dispInFlash(game, ++config["audio/suppress_center_channel"]);
			return;
		case Key::Synth: m_audio.toggleSynth(m_song->getVocalTrack(m_selectedTrack).notes); return;
		case Key::Vocals: {
			auto& mute = config["audio/mute_vocals_track"];
			mute.b() = !mute.b();
			m_audio.streamFade("Vocals", mute.b() ? 0.0 : 1.0);
			dispInFlash(game, mute);
			return;
		}
		case Key::Karaoke: {
			auto& karaoke = config["game/karaoke_mode"];
			if (karaoke.ui() >= 2) karaoke.ui() = 0;
			else ++karaoke;
			dispInFlash(game, karaoke);
			return;
		}
		case Key::Text: {
			auto& style = config["game/Textstyle"];
			style.ui() = style.ui() ? 0 : 1;
			dispInFlash(game, style);
			return;
		}
		case Key::Pitch: dispInFlash(game, ++config["game/pitch"]); return;
		case Key::Webcam:
			if (!Webcam::enabled()) return;
			if (!m_cam) {
				try { m_cam = std::make_unique<Webcam>(game.getWindow(), config["graphic/webcamid"].ui()); }
				catch (std::exception const& e) {
					SpdLogger::error(LogSystem::WEBCAM, "Exception={}", e.what());
					return;
				}
			}
			dispInFlash(game, ++config["graphic/webcam"]);
			m_cam->pause(!config["graphic/webcam"].b());
			return;
		case Key::VideoEarlier: dispInFlash(game, --config["audio/video_delay"]); return;
		case Key::VideoLater: dispInFlash(game, ++config["audio/video_delay"]); return;
		case Key::RoundTripDown: dispInFlash(game, --config["audio/round-trip"]); return;
		case Key::RoundTripUp: dispInFlash(game, ++config["audio/round-trip"]); return;
		case Key::ControllerEarlier: dispInFlash(game, --config["audio/controller_delay"]); return;
		case Key::ControllerLater: dispInFlash(game, ++config["audio/controller_delay"]); return;
		case Key::Home: m_audio.seekPos(0.0); break;
		case Key::Forward:
		case Key::Backward: {
			bool forward = cmd == Key::Forward;
			double pos = m_audio.getPosition();
			Song::SongSection section("error", 0);
			if (forward ? m_song->getNextSection(pos, section) : m_song->getPrevSection(pos, section)) {
				m_audio.seekPos(section.begin);
				SpdLogger::info(LogSystem::DANCING, "Section={}", section.name);
			} else m_audio.seek(forward ? 5.0 : -5.0);
			if (forward) return;
			break;
		}
		case Key::Reload:
		case Key::Restart: {
			double time = m_audio.getPosition();
			exit();
			m_song->reload();
			enter();
			if (m_ready && cmd == Key::Reload) {
				m_audio.pause();
				std::this_thread::sleep_for(500ms);
				m_audio.seekPos(time);
			}
			return;
		}
	}
	for (auto& singer: m_layout_singer) singer->reset();
}

namespace {
	const float arMin = 1.33f;
	const float arMax = 2.35f;

	void fillBG(Window& window) {
		Dimensions dim(arMin);
		dim.fixedWidth(1.0f);
		glutil::VertexArray va;
		va.texCoord(0,0).vertex(dim.x1(), dim.y1());
		va.texCoord(0,0).vertex(dim.x2(), dim.y1());
		va.texCoord(0,0).vertex(dim.x1(), dim.y2());
		va.texCoord(0,0).vertex(dim.x2(), dim.y2());
		getShader(window, "texture").bind();
		va.draw();
	}
}

void ScreenSing::prepare() {
	if (!m_ready) return;
	// Enable/disable controllers as needed (mostly so that keyboard navigation will not be obstructed).
	getGame().controllers.enableEvents(m_song->hasControllers() && !m_menu.isOpen() && !m_score_window.get());
	double time = m_audio.getPosition();
	if (m_video) m_video->prepare(time);
	// Menu mangling
	// We don't allow instrument menus during global menu
	// except for joining, in which case global menu is closed
	if (m_menu.isOpen()) {
		for (auto& i: m_instruments) {
			if (i->joining(time)) m_menu.close(); else i->toggleMenu(0);
		}
	}
}

size_t ScreenSing::players() const {
	auto& analyzers = m_audio.analyzers();

	return (analyzers.empty() ? 1 : analyzers.size());
}

void ScreenSing::draw() {
	if (!m_ready) return;
	auto& window = getGame().getWindow();
	// Get the time in the song
	double length = m_audio.getLength();
	double time = m_audio.getPosition();
	time -= config["audio/video_delay"].f();
	auto timer = sing::timer(time, length);

	// Rendering starts
	{
		Transform ft(window, farTransform());
		float ar = arMax;
		// Background image
		if (!m_background || m_background->empty()) {
			auto path = m_backgrounds.getRandom();
			if (!path.empty()) m_background = std::make_unique<Texture>(path);
		}
		if (m_background) ar = m_background->dimensions.ar();
		if (ar > arMax || (m_video && ar > arMin)) fillBG(window);  // Fill white background to avoid black borders
		if (m_background) m_background->draw(window);
		// Webcam
		if (m_cam && config["graphic/webcam"].b())
			m_cam->render();
		// Video
		if (m_video) {
			m_video->render(window, time);
			float tmp = m_video->dimensions().ar();
			if (tmp > 0.0f) ar = tmp;
		}
		// Top/bottom borders
		ar = clamp(ar, arMin, arMax);
		float offset = 0.5f / ar + 0.2f;
		theme->bg_bottom.dimensions.fixedWidth(1.0f).bottom(offset);
		theme->bg_bottom.draw(window);
		theme->bg_top.dimensions.fixedWidth(1.0f).top(-offset);
		theme->bg_top.draw(window);
	}

	for (unsigned i = 0; i < m_layout_singer.size(); ++i) m_layout_singer[i]->hideLyrics(m_audio.isPaused());

	instrumentLayout(time);

	if (m_engine && !m_score_window) m_engine->present();
	bool fullSinger = m_instruments.empty() && m_layout_singer.size() <= 1;
	for (unsigned i = 0; i < m_layout_singer.size(); ++i) {
		m_layout_singer[i]->draw(window, time, fullSinger ? LayoutSinger::PositionMode::FULL : (i == 0 ? LayoutSinger::PositionMode::TOP : LayoutSinger::PositionMode::BOTTOM));
	}

	auto state = playback(time);
	auto status = m_stage->phase(time, state.menu);
	bool karaoke = config["game/karaoke_mode"].ui() != 0;

	// Compute and draw the timer and the progressbar
	{
		unsigned t = timer.seconds;
		m_progress->dimensions.fixedWidth(0.4f).left(-0.5f).screenTop();
		theme->timer.dimensions.screenTop(0.5f * m_progress->dimensions.h());
		theme->songinfo.dimensions.screenBottom(-0.01f);
		m_progress->draw(window, timer.progress, timer.ready);

		Song::SongSection section("error", 0);
		std::string statustxt;
		if (m_song->getPrevSection(t - 1.0, section)) {
			statustxt = fmt::format("{:02d}:{:02d} - {}", (t / 60), (t % 60), (section.name));
		} else {
			statustxt = fmt::format("{:02d}:{:02d}", (t / 60), (t % 60));
		}

		if (!m_score_window.get() && m_instruments.empty() && !m_layout_singer.empty()) {
			auto caption = m_stage->caption(status, karaoke, state.autoplay, !m_audio.analyzers().empty(),
				m_statusTextSwitch.get() == 0);
			switch (caption.prompt) {
				case sing::Prompt::None: break;
				case sing::Prompt::Skip: statustxt += _("   ENTER to skip instrumental break"); break;
				case sing::Prompt::Autoplay: statustxt += _("   Autoplay enabled"); break;
				case sing::Prompt::Grading: statustxt += _("   Remember to wait for grading!"); break;
				case sing::Prompt::Prepare: statustxt += _("   Prepare for the next song!"); break;
				case sing::Prompt::Choose: statustxt += _("   Choose your next song!"); break;
			}
			if (caption.restart_timer) m_statusTextSwitch.setValue(1);
		}
		theme->timer.draw(window, statustxt);
	}

	sing::Grading grading{karaoke, m_song->hasControllers(), !m_song->instrumentTracks.parts.empty() || !m_song->danceTracks.empty(),
		length, m_score_window && m_score_window->empty(), m_score_window && m_quitTimer.get() == 0.0};
	switch (m_stage->outcome(state, grading, status)) {
		case sing::Outcome::Continue: break;
		case sing::Outcome::Playlist: getGame().activateScreen("Playlist"); return;
		case sing::Outcome::Advance: activateNextScreen(); return;
		case sing::Outcome::Fade: m_audio.fadeoutCurrent(); [[fallthrough]];
		case sing::Outcome::Draw: m_score_window->draw(); break;
		case sing::Outcome::Grade:
			m_quitTimer.setValue(config["game/results_timeout"].ui());
			grade();
			break;
	}

	// Menus on top of everything
	for (auto& i: m_instruments)
		if (i->menuOpen())
			i->drawMenu();
	if (m_menu.isOpen())
		drawMenu();
	if(!keyPressed && m_DuetTimeout.get() == 0) {
		m_menu.action(getGame());
	}
	std::string songinfo = m_song->artist + " - " + m_song->title;
	theme->songinfo.draw(window, songinfo);
}

void ScreenSing::drawMenu() {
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
	std::size_t player = 0;
	auto& analyzers = m_audio.analyzers();
	for (MenuOptions::const_iterator it = m_menu.begin(); it != m_menu.end(); ++it) {
		// Pick the font object
		SvgTxtTheme* txt = &th.option_selected;
		if (cur != &*it)
			txt = &(th.getCachedOption(it->getName()));
		// Set dimensions and draw
		txt->dimensions.middle(x).center(y);
		txt->draw(window, it->getName());
		if (it->value == &m_vocalTracks[player]) {
			if (player < analyzers.size()) {
				auto const color = getMicrophoneColor(analyzers[player].getId());
				ColorTrans c(window, color);
				m_player_icon->dimensions.right(x).fixedHeight(0.040f).center(y);
				m_player_icon->draw(window);
			}
			player++;
		}

		w = std::max(w, txt->w() + 2 * step); // Calculate the widest entry
		y += step;
	}
	if (cur->getComment() != "") {
		th.comment.dimensions.middle(0.0f).screenBottom(-0.08f);
		th.comment.draw(window, cur->getComment());
	}
	m_menu.dimensions.stretch(w, h);
}

