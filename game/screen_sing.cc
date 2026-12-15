#include "screen_sing.hh"

#include "backgrounds.hh"
#include "dancegraph.hh"
#include "assets.hh"
#include "database.hh"
#include "fs.hh"
#include "graphic/glutil.hh"
#include "guitargraph.hh"
#include "i18n.hh"
#include "menu.hh"
#include "screen_players.hh"
#include "util.hh"
#include "video.hh"
#include "webcam.hh"
#include "screen_songs.hh"
#include "graphic/video_driver.hh"

#include <algorithm>
#include <iostream>
#include <optional>
#include <stdexcept>
#include <utility>

#if 0 // Translation keys selected by the Rust results panel.
_("Perfect") _("Excellent") _("Great") _("Good") _("OK")
_("No player!") _("Hit singer") _("Lead singer") _("Maniac") _("Hoofer")
_("Virtuoso") _("Rocker") _("Rising star") _("Amateur") _("Loser") _("Tone deaf")
#endif

ScreenSing::ScreenSing(Game& game, devices::Session& audio, Database& database, Backgrounds& bgs):
	Screen(game), m_audio(audio), m_database(database), m_backgrounds(bgs)
{}

struct ScreenSing::Host final: sing::StageHost {
	ScreenSing& screen;
	Game& game;
	// Unwind the background transform even if a texture or camera fails.
	std::optional<Transform> backdropTransform;
	sing::Stage const& state() const noexcept override { return *screen.m_stage; }
	void prepare_video(double time) override {
		if (screen.m_video) screen.m_video->prepare(time);
	}
	double video_delay() const override { return config["audio/video_delay"].f(); }
	sing::Layers begin_background() override {
		backdropTransform.emplace(game.getWindow(), farTransform());
		auto& image = screen.m_background;
		if (!image || image->empty()) {
			auto path = screen.m_backgrounds.getRandom();
			if (!path.empty()) image = std::make_unique<Texture>(path);
		}
		return {bool(image), image ? image->dimensions.aspect : 0.0f,
			bool(screen.m_video), bool(screen.m_cam), virtH()};
	}
	void fill_background(textures::Quad const& quad) override {
		bindShader(game.getWindow().programs().texture);
		glutil::drawVertices(GL_TRIANGLE_STRIP, quad.vertices.data(), 4);
	}
	void draw_background() override { screen.m_background->draw(game.getWindow()); }
	void draw_camera() override { screen.m_cam->render(); }
	float draw_video(double time) override {
		screen.m_video->render(game.getWindow(), time);
		return screen.m_video->dimensions().aspect;
	}
	void finish_background(float offset) override {
		auto& theme = *screen.theme;
		theme.bg_bottom->dimensions.fixed_width(1.0f).bottom_at(offset);
		theme.bg_bottom->draw(game.getWindow());
		theme.bg_top->dimensions.fixed_width(1.0f).top_at(-offset);
		theme.bg_top->draw(game.getWindow());
		backdropTransform.reset();
	}
	void update_scores() override { screen.m_database.cur->update_scoring(screen.m_song->vocals, false); }
	std::uint32_t karaoke_mode() const override { return config["game/karaoke_mode"].ui(); }
	bool progressive() const override { return config["game/Textstyle"].ui() != 0; }
	bool microphones() const override { return screen.m_audio.inputs().count() != 0; }
	void draw_singers(sing::VocalScene scene) override {
		if (!screen.m_vocalTheme) return;
		runtime().singers().draw(TextRenderer{}, game.getWindow(), screen.m_song->vocals, *screen.m_database.cur,
			*screen.m_vocalTheme, {scene, config["game/difficulty"].ui(), config["game/pitch"].b()});
	}
	void draw_timer(sing::Hud const& hud) override {
		auto& theme = *screen.theme;
		auto& progress = *screen.m_progress;
		sing::place_hud(progress.dimensions, theme.timer.dimensions, theme.songinfo.dimensions);
		progress.paint(TextRenderer{}, game.getWindow(), hud.timer.progress, hud.timer.ready);
		runtime().prepare_labels(chart(), hud);
		theme.timer.draw_bytes(TextRenderer{}, game.getWindow(), runtime().timer_label());
	}
	explicit Host(ScreenSing& target): screen(target), game(target.getGame()) {}
	sing::Stage& runtime() noexcept override { return *screen.m_stage; }
	library::Chart const& chart() const noexcept override { return *screen.m_song; }
	playback::Output const& output() const noexcept override { return screen.m_audio.output(); }
	void progress(rust::Str message, float value) override { game.loading(std::string(message), value); }
	bool option(rust::Str key) const override { return config[std::string(key)].b(); }
	bool camera() override {
		if (!Webcam::enabled()) return false;
		if (!screen.m_cam) screen.m_cam = std::make_unique<Webcam>(game.getWindow(), config["graphic/webcamid"].ui());
		return true;
	}
	void video() override { screen.m_video = std::make_unique<Video>(chart()); }
	void graphics() override { screen.reloadGL(); }
	void notes() override { loadSong(*screen.m_song, library::LoadPass::Notes, false); }
	void activate(rust::Str name) override { game.activateScreen(std::string(name)); }
	void warning(rust::Str message) override { game.dialog(std::string(message)); }
	rust::String label(rust::Str name) const override { return _(std::string(name)); }
	void voices() override { screen.prepareVoicesMenu(); }
	void hide_logo() override { game.showLogo(false); }
	bool results() const noexcept override { return bool(screen.m_score_window); }
	void help(float alpha) override {
		auto& window = game.getWindow();
		ColorTrans c(window, Color::alpha(alpha));
		screen.m_help->draw(window);
	}
	void mix(bool mute) override { output().mix_stage(runtime(), *screen.m_song, mute); }
	input::Router& router() noexcept override { return game.controllers->router(); }
	void join_hint(rust::Str message) override { game.flashMessage(std::string(message), 0.0f, 0.1f, 0.1f); }
	void add_dancer(input::Claim device) override {
		auto graph = std::make_unique<DanceGraph>(game, screen.m_audio, *screen.m_song, std::move(device));
		runtime().instruments().add(std::move(graph));
	}
	void add_instrument(input::Claim device) override {
		auto slot = runtime().instruments().size();
		auto graph = std::make_unique<GuitarGraph>(game, screen.m_audio, *screen.m_song, std::move(device), slot);
		runtime().instruments().add(std::move(graph));
	}
	void grade() override { screen.grade(); }
	std::uint32_t results_timeout() const override { return config["game/results_timeout"].ui(); }
	bool empty_results() const override { return !screen.m_score_window || screen.m_database.scores->rows().empty(); }
	void draw_results() override {
		if (auto& panel = screen.m_score_window)
			(*panel)->draw(TextRenderer{}, game.getWindow(), *screen.m_database.scores);
	}
	void draw_instrument_menus() override { runtime().instruments().draw_menus(); }
	void draw_stage_menu() override {
		MenuOverlay panel(game.getWindow(), *screen.m_menuTheme, screen.m_player_icon.get());
		screen.m_menuWidth = screen.m_stage->paint_menu(panel, screen.m_menuWidth, screen.m_audio.inputs());
	}
	void draw_title() override { screen.theme->songinfo.draw_bytes(TextRenderer{}, game.getWindow(), screen.m_stage->song_label()); }
	void setup_vocals() override { screen.setupVocals(); }
	void mark_broken() override { screen.m_database.setBroken(screen.m_song, true); }
	bool post_scores() override {
		screen.m_database.addSong(screen.m_song);
		return screen.m_database.reachedHiscore(screen.m_song);
	}
	bool karaoke() const override { return config["game/karaoke_mode"].ui() != 0; }
	void player_song() override {
		auto* players = dynamic_cast<ScreenPlayers*>(game.getScreen("Players"));
		assert(players);
		players->setSong(screen.m_song);
	}
	void apply(settings::Edit const& edit) override { config[std::string(edit.name)].apply(edit); }
	void flash(rust::Str key) override {
		auto& option = config[std::string(key)];
		game.flashMessage(std::string(option.short_desc) + ": " + displayValue(option));
	}
	void pause_camera(bool paused) override { screen.m_cam->pause(paused); }
	void leave() override { screen.exit(); }
	void reload_chart() override {
		loadSong(*screen.m_song, library::LoadPass::Reload);
		screen.m_database.setBroken(screen.m_song, chart().broken);
	}
	void reenter() override { screen.enter(); }
	void reset_lyrics() override { runtime().singers().reset(); }
};

void ScreenSing::enter() {
	Host host(*this);
	try {
		sing::enter(host, {_("Initializing webcam..."), _("Loading video..."), _("Loading song..."),
			_("Loading menu..."), _("Loading complete"), _("Song contains broken tracks!"), _("Instrumental")});
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
}

void ScreenSing::prepareVoicesMenu() {
	auto players = std::min<std::size_t>(m_audio.inputs().count(), AUDIO_MAX_ANALYZERS);
	if (m_stage->choose_parts(players, m_song->vocals, {
		{_("Start"), _("Start performing")}, {_("Quit"), _("Exit to song browser")},
		_("Duet mode"), _("Normal mode"), _("Switch between duet and regular singing mode"), _("Change vocal track")
	})) setupVocals();
}

void ScreenSing::setupVocals() {
	auto& vocals = m_song->vocals;
	auto voices = m_database.cur->select_parts(*m_stage, vocals);
	if (!voices.visible.empty()) {
		m_vocalTheme = theme;
		m_stage->singers().load(TextRenderer{}, vocals, voices, config["game/notegraphscalingmode"].ui());
		SpdLogger::debug(LogSystem::SINGING, "Vocal layout order={} (top-to-bottom)", std::string(voices.layout_names));
	}
	m_database.scores->start_vocals(*m_database.cur, m_audio.inputs(), vocals, voices, m_audio.output());
	createPauseMenu();
	m_audio.output().pause(false);
}

void ScreenSing::createPauseMenu() {
	bool skip = !getGame().getCurrentPlayList().empty() || config["game/autoplay"].b();
	m_stage->pause_options(skip, {
		{_("Resume"), _("Back to performing!")},
		{_("Restart"), _("Start the song\nfrom the beginning")},
		{_("Skip"), _("Skip current song")},
		{_("Abort"), _("Exit to song browser and mark song broken")},
		{_("Quit"), _("Exit to song browser")}
	});
}

void ScreenSing::reloadGL() {
	// Load UI graphics
	theme = std::make_shared<notegraph::SingTheme>(notegraph::sing_theme(TextRenderer{}));
	m_stage->set_prompts({
		_("   ENTER to skip instrumental break"), _("   Autoplay enabled"),
		_("   Remember to wait for grading!"), _("   Prepare for the next song!"), _("   Choose your next song!"),
		{_("Press UP to join dance!"), _("Step UP to join!")},
		{_("Press 1 to join guitar!"), _("Press GREEN to join!")},
		{_("Press SPACE to join drums!"), _("KICK to join!")}
	});
	m_menuTheme = std::make_unique<notegraph::InstrumentMenuTheme>(notegraph::instrument_menu_theme(TextRenderer{}));
	m_pause_icon = std::make_unique<Texture>(findFile("sing_pause.svg"));
	m_player_icon = std::make_unique<Texture>(findFile("sing_pbox.svg")); // For duet menu
	m_help = std::make_unique<Texture>(findFile("instrumenthelp.svg"));
	m_progress = notegraph::song_progress(TextRenderer{});
	// Load background
	if (!m_song->background.bytes.empty()) m_background = std::make_unique<Texture>(assets::path(m_song->background));
}

void ScreenSing::exit() {
	getGame().controllers->router().enable_devices(false);
	m_database.cur->clear();
	m_score_window.reset();
	m_stage->clear_views();
	m_vocalTheme.reset();
	m_help.reset();
	m_pause_icon.reset();
	m_player_icon.reset();
	m_cam.reset();
	m_video.reset();
	m_background.reset();
	m_song->drop_notes();
	m_menuTheme.reset();
	theme.reset();
	m_stage->reset();
	fadeMusic(m_audio, 0);
	if (m_audio.output().paused()) m_audio.toggle_pause();
	getGame().showLogo();
}

void ScreenSing::grade() {
	m_database.scores->finish_vocals(*m_database.cur, m_song->vocals);
	TextRenderer painter;
	auto panel = highscores::score_panel(painter);
	getGame().showLogo();
	panel->grade(painter, *m_database.scores, *m_database.cur, m_stage->instruments());
	m_score_window = std::move(panel);
}

void ScreenSing::manageEvent(input::Action const& event) {
	Host host(*this);
	try { sing::stage_event(host, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSing::screenInput(desktop::ScreenInput const& event) {
	Host host(*this);
	try { sing::stage_input(host, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSing::prepare() {
	Host host(*this);
	try { sing::prepare_stage(host); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSing::draw() {
	Host host(*this);
	try { sing::render_stage(host); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
