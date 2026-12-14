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
#include <array>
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
	m_stage->start();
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
	double setup_delay = sing::setup_delay(m_song->hasControllers());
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
	auto const& tracks = m_song->vocalTracks;
	auto menu = sing::voice_menu(players(), tracks.size(), m_duet.ui() == 0);
	m_menu.clear();
	m_menu.add(MenuOption(_("Start"), _("Start performing"))).call([this]{ setupVocals(); });
	if (menu.choose_mode) {
		m_duet.addEnum(_("Duet mode"));
		m_duet.addEnum(_("Normal mode"));
		m_menu.add(MenuOption("", _("Switch between duet and regular singing mode"))).changer(m_duet, "song/duet");
	}
	for (std::size_t player = 0; player < menu.defaults.size(); ++player) {
		auto& vocal = m_vocalTracks[player];
		for (auto const& track: tracks) vocal.addEnum(track.second.name);
		switch (menu.defaults[player]) {
			case sing::Voice::Default: break;
			case sing::Voice::Lead: vocal.selectEnum(m_song->getVocalTrack(TrackName::VOCAL_LEAD).name); break;
			case sing::Voice::Second: vocal.selectEnum(m_song->getVocalTrack(SongParserUtil::DUET_P2).name); break;
			case sing::Voice::Together: vocal.selectEnum(m_song->getVocalTrack(SongParserUtil::DUET_BOTH).name); break;
		}
		m_menu.add(MenuOption("", _("Change vocal track"))).changer(vocal);
	}
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
	m_menu.select(moveSelectionTo);
	m_menu.open();
	if (menu.start) setupVocals();
}

void ScreenSing::setupVocals() {
	m_engine.reset();
	m_database.cur.clear();
	std::array<std::uint16_t, AUDIO_MAX_ANALYZERS> choices{};
	for (std::size_t i = 0; i < players(); ++i) choices[i] = m_vocalTracks[i].ui();
	auto voices = sing::voices({choices.data(), players()}, m_duet.ui() == 0, m_song->vocalTracks.size());
	if (!voices.visible.empty()) {
		m_layout_singer.clear();
		std::string names;
		for (auto index: voices.visible) {
			auto& track = m_song->getVocalTrack(index);
			if (!names.empty()) names += ", ";
			names += track.name;
			auto scaler = NoteGraphScalerFactory(config).create(track);
			m_layout_singer.push_back(std::make_unique<LayoutSinger>(track, m_database, scaler, theme));
		}
		SpdLogger::debug(LogSystem::SINGING, "Vocal layout order={} (top-to-bottom)", names);
		if (!m_audio.analyzers().empty()) {
			Engine::VocalTrackPtrs tracks;
			for (auto index: voices.selected) tracks.push_back(&m_song->getVocalTrack(index));
			m_engine = std::make_unique<Engine>(m_audio, std::move(tracks), m_database);
		}
	}
	createPauseMenu();
	if (!voices.selected.empty()) {
		auto const& track = voices.combined ? m_song->getVocalTrack(SongParserUtil::DUET_BOTH)
			: m_song->getVocalTrack(voices.selected[0]);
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
	m_stage->interact();
	m_stage->arm_results(config["game/results_timeout"].ui());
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
	m_stage->interact();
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
			auto target = m_song->timeline.seek(m_audio.getPosition(), forward);
			if (target.absolute) {
				m_audio.seekPos(target.seconds);
				SpdLogger::info(LogSystem::DANCING, "Section={}", std::string(m_song->timeline.sections.at(target.section).name));
			} else m_audio.seek(target.seconds);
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
	void fillBG(Window& window, float aspect) {
		Dimensions dim(aspect);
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
	return std::clamp<std::size_t>(m_audio.analyzers().size(), 1, std::size(m_vocalTracks));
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
		// Background image
		if (!m_background || m_background->empty()) {
			auto path = m_backgrounds.getRandom();
			if (!path.empty()) m_background = std::make_unique<Texture>(path);
		}
		auto bg = sing::backdrop(bool(m_background), m_background ? m_background->dimensions.ar() : 0.0f, bool(m_video));
		if (bg.fill) fillBG(window, bg.fill_aspect);
		if (m_background) m_background->draw(window);
		if (m_cam && config["graphic/webcam"].b()) m_cam->render();
		if (m_video) m_video->render(window, time);
		float offset = bg.border(m_video ? m_video->dimensions().ar() : 0.0f);
		theme->bg_bottom.dimensions.fixedWidth(1.0f).bottom(offset);
		theme->bg_bottom.draw(window);
		theme->bg_top.dimensions.fixedWidth(1.0f).top(-offset);
		theme->bg_top.draw(window);
	}

	for (unsigned i = 0; i < m_layout_singer.size(); ++i) m_layout_singer[i]->hideLyrics(m_audio.isPaused());

	instrumentLayout(time);

	if (m_engine && !m_score_window) m_engine->present();
	for (std::size_t i = 0; i < m_layout_singer.size(); ++i) {
		auto position = sing::singer_position(i, m_layout_singer.size(), !m_instruments.empty());
		m_layout_singer[i]->draw(window, time, position);
	}

	auto state = playback(time);
	auto status = m_stage->phase(time, state.menu);
	bool karaoke = config["game/karaoke_mode"].ui() != 0;

	// Compute and draw the timer and the progressbar
	{
		m_progress->dimensions.fixedWidth(0.4f).left(-0.5f).screenTop();
		theme->timer.dimensions.screenTop(0.5f * m_progress->dimensions.h());
		theme->songinfo.dimensions.screenBottom(-0.01f);
		m_progress->draw(window, timer.progress, timer.ready);

		std::string statustxt(m_song->timeline.clock_text(timer.seconds));

		if (!m_score_window.get() && m_instruments.empty() && !m_layout_singer.empty()) {
			switch (m_stage->prompt(status, karaoke, state.autoplay, !m_audio.analyzers().empty())) {
				case sing::Prompt::None: break;
				case sing::Prompt::Skip: statustxt += _("   ENTER to skip instrumental break"); break;
				case sing::Prompt::Autoplay: statustxt += _("   Autoplay enabled"); break;
				case sing::Prompt::Grading: statustxt += _("   Remember to wait for grading!"); break;
				case sing::Prompt::Prepare: statustxt += _("   Prepare for the next song!"); break;
				case sing::Prompt::Choose: statustxt += _("   Choose your next song!"); break;
			}
		}
		theme->timer.draw(window, statustxt);
	}

	sing::Grading grading{karaoke, m_song->hasControllers(), m_song->hasControllers(),
		length, m_score_window && m_score_window->empty(), m_score_window && m_stage->results_expired()};
	switch (m_stage->outcome(state, grading, status)) {
		case sing::Outcome::Continue: break;
		case sing::Outcome::Playlist: getGame().activateScreen("Playlist"); return;
		case sing::Outcome::Advance: activateNextScreen(); return;
		case sing::Outcome::Fade: m_audio.fadeoutCurrent(); [[fallthrough]];
		case sing::Outcome::Draw: m_score_window->draw(); break;
		case sing::Outcome::Grade:
			m_stage->arm_results(config["game/results_timeout"].ui());
			grade();
			break;
	}

	// Menus on top of everything
	for (auto& i: m_instruments)
		if (i->menuOpen())
			i->drawMenu();
	if (m_menu.isOpen())
		drawMenu();
	if (m_stage->start_default()) {
		m_menu.action(getGame());
	}
	std::string songinfo = m_song->artist + " - " + m_song->title;
	theme->songinfo.draw(window, songinfo);
}

void ScreenSing::drawMenu() {
	auto& window = getGame().getWindow();
	auto& analyzers = m_audio.analyzers();
	std::size_t player = 0;
	m_menu.drawOverlay(window, *m_menuTheme, [&](ConfigItem const* value, float x, float y) {
		if (player >= analyzers.size() || player >= std::size(m_vocalTracks) || value != &m_vocalTracks[player]) return;
		ColorTrans color(window, getMicrophoneColor(analyzers[player++].getId()));
		m_player_icon->dimensions.right(x).fixedHeight(0.040f).center(y);
		m_player_icon->draw(window);
	});
}
