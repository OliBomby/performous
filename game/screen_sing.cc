#include "screen_sing.hh"

#include "game.hh"
#include "graphic/text_renderer.hh"
#include "song.hh"
#include "assets.hh"
#include "database.hh"
#include "fs.hh"
#include "graphic/glutil.hh"
#include "graphic/transform.hh"
#include "instruments.hh"
#include "i18n.hh"
#include "menu.hh"
#include "screen_players.hh"
#include "util.hh"
#include "webcam.hh"
#include "screen_songs.hh"
#include "performous-core/src/display.rs.h"

#include <optional>
#include <stdexcept>
#include <utility>

#if 0 // Translation keys selected by the Rust results panel.
_("Perfect") _("Excellent") _("Great") _("Good") _("OK")
_("No player!") _("Hit singer") _("Lead singer") _("Maniac") _("Hoofer")
_("Virtuoso") _("Rocker") _("Rising star") _("Amateur") _("Loser") _("Tone deaf")
#endif

#if 0 // Translation keys selected by the Rust singing screen.
_("Initializing webcam...") _("Loading video...") _("Loading song...")
_("Loading menu...") _("Loading complete") _("Song contains broken tracks!")
_("Instrumental") _("Start") _("Start performing") _("Quit") _("Exit to song browser")
_("Duet mode") _("Normal mode") _("Switch between duet and regular singing mode")
_("Change vocal track") _("Resume") _("Back to performing!") _("Restart")
_("Start the song\nfrom the beginning") _("Skip") _("Skip current song") _("Abort")
_("Exit to song browser and mark song broken") _("   ENTER to skip instrumental break")
_("   Autoplay enabled") _("   Remember to wait for grading!")
_("   Prepare for the next song!") _("   Choose your next song!")
_("Press UP to join dance!") _("Step UP to join!") _("Press 1 to join guitar!")
_("Press GREEN to join!") _("Press SPACE to join drums!") _("KICK to join!")
#endif

ScreenSing::ScreenSing(Game& game, devices::Session& audio, Database& database, assets::Backgrounds& bgs):
	Screen(game), m_audio(audio), m_database(database), m_backgrounds(bgs)
{}

struct ScreenSing::Host final: sing::StageHost {
	ScreenSing& screen;
	Game& game;
	// Unwind the background transform even if a texture or camera fails.
	std::optional<Transform> backdropTransform;
	sing::Stage const& state() const noexcept override { return *screen.m_stage; }
	void prepare_video(double time) override {
		runtime().media().prepare(TextRenderer{}, time);
	}
	double video_delay() const override { return config["audio/video_delay"].f(); }
	sing::Layers begin_background() override {
		backdropTransform.emplace(game.getWindow(), display::configured_background(*config.live));
		auto& media = runtime().media();
		media.fallback(TextRenderer{}, screen.m_backgrounds);
		return {media.has_picture(), media.picture_aspect(TextRenderer{}), media.has_movie(), media.has_camera(), virtH()};
	}
	void fill_background(textures::Quad const& quad) override {
		bindShader(game.getWindow().programs().texture);
		glutil::drawVertices(GL_TRIANGLE_STRIP, quad.vertices.data(), 4);
	}
	void draw_background() override { runtime().media().draw_picture(TextRenderer{}, game.getWindow()); }
	void draw_camera() override { runtime().media().draw_camera(TextRenderer{}, game.getWindow()); }
	float draw_video(double time) override {
		return runtime().media().draw_movie(TextRenderer{}, game.getWindow(), time);
	}
	void finish_background(float offset) override {
		state().borders(TextRenderer{}, game.getWindow(), offset);
		backdropTransform.reset();
	}
	void update_scores() override { screen.m_database.cur->update_scoring(screen.m_song->vocals, false); }
	std::uint32_t karaoke_mode() const override { return config["game/karaoke_mode"].ui(); }
	bool progressive() const override { return config["game/Textstyle"].ui() != 0; }
	bool microphones() const override { return screen.m_audio.inputs().count() != 0; }
	void draw_singers(sing::VocalScene scene) override {
		runtime().draw_voices(TextRenderer{}, game.getWindow(), screen.m_song->vocals, *screen.m_database.cur,
			{scene, config["game/difficulty"].ui(), config["game/pitch"].b()});
	}
	void draw_timer(sing::Hud const& hud) override {
		runtime().draw_clock(TextRenderer{}, game.getWindow(), chart(), hud);
	}
	explicit Host(ScreenSing& target): screen(target), game(target.getGame()) {}
	sing::Stage& runtime() noexcept override { return *screen.m_stage; }
	library::Chart const& chart() const noexcept override { return *screen.m_song; }
	playback::Output const& output() const noexcept override { return screen.m_audio.output(); }
	void progress(rust::Str message, float value) override { game.loading(std::string(message), value); }
	bool option(rust::Str key) const override { return config[std::string(key)].b(); }
	bool camera() override {
		if (!Webcam::enabled()) return false;
		runtime().media().open_camera(TextRenderer{});
		return true;
	}
	void video() override { runtime().media().open_movie(TextRenderer{}, chart()); }
	void graphics() override { screen.reloadGL(); }
	void notes() override { loadSong(*screen.m_song, library::LoadPass::Notes, false); }
	void activate(rust::Str name) override { game.activateScreen(std::string(name)); }
	void warning(rust::Str message) override { game.dialog(std::string(message)); }
	rust::String label(rust::Str name) const override { return _(std::string(name)); }
	void voices() override { screen.setupVocals(true); }
	void hide_logo() override { game.showLogo(false); }
	bool results() const noexcept override { return state().has_results(); }
	void help(float alpha) override { state().draw_help(TextRenderer{}, game.getWindow(), alpha); }
	void mix(bool mute) override { output().mix_stage(runtime(), *screen.m_song, mute); }
	input::Router& router() noexcept override { return game.controllers->router(); }
	void join_hint(rust::Str message) override { game.flashMessage(std::string(message), 0.0f, 0.1f, 0.1f); }
	void play_instruments(double time) override {
		drawInstruments(game, runtime(), output(), chart(), time);
	}
	void add_instrument(input::Claim device) override {
		runtime().instruments().add(TextRenderer{}, output(), chart(), std::move(device));
	}
	void grade() override {
		runtime().grade_song(TextRenderer{}, screen.m_song->vocals, *screen.m_database.cur,
			*screen.m_database.scores, game.banners());
	}
	std::uint32_t results_timeout() const override { return config["game/results_timeout"].ui(); }
	bool empty_results() const override { return state().empty_results(*screen.m_database.scores); }
	void draw_results() override {
		runtime().draw_results(TextRenderer{}, game.getWindow(), *screen.m_database.scores);
	}
	void draw_instrument_menus() override { runtime().instruments().draw_menus(TextRenderer{}, game.getWindow()); }
	void draw_stage_menu() override {
		runtime().paint_menu(TextRenderer{}, game.getWindow(), screen.m_audio.inputs());
	}
	void draw_title() override { runtime().draw_title(TextRenderer{}, game.getWindow()); }
	void setup_vocals() override { screen.setupVocals(false); }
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
	void flash(rust::Str key) override { game.flashSetting(key); }
	void pause_camera(bool paused) override { runtime().media().pause_camera(paused); }
	void leave() override { screen.exit(); }
	void reload_chart() override {
		loadSong(*screen.m_song, library::LoadPass::Reload);
		screen.m_database.setBroken(screen.m_song, chart().broken);
	}
	void reenter() override { screen.enter(); }
	void reset_lyrics() override { runtime().reset_lyrics(); }
};

void ScreenSing::enter() {
	Host host(*this);
	try {
		sing::load_stage(host, TextRenderer{});
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
}

void ScreenSing::setupVocals(bool choose) {
	m_stage->open_vocals({TextRenderer{}, m_audio, getGame().getCurrentPlayList(), AUDIO_MAX_ANALYZERS},
		m_song->vocals, *m_database.cur, *m_database.scores, choose);
}

void ScreenSing::reloadGL() {
	m_stage->reload_screen(TextRenderer{}, *m_song);
}

void ScreenSing::exit() {
	try {
		m_stage->leave_song(TextRenderer{}, getGame().controllers->router(), *m_database.cur,
			*m_song, m_audio, getGame().banners());
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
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
