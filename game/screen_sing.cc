#include "screen_sing.hh"

#include "game.hh"
#include "graphic/text_renderer.hh"
#include "song.hh"
#include "assets.hh"
#include "performous-core/src/scores.rs.h"
#include "fs.hh"
#include "instruments.hh"
#include "i18n.hh"
#include "menu.hh"
#include "util.hh"
#include "webcam.hh"
#include "songs.hh"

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

ScreenSing::ScreenSing(Game& game, devices::Session& audio, highscores::Store& database, assets::Backgrounds& bgs):
	Screen(game), m_audio(audio), m_database(database), m_backgrounds(bgs)
{}

std::shared_ptr<Song> const& ScreenSing::song() const noexcept {
	return getGame().playing().stage_song();
}

struct ScreenSing::Host final: sing::StageHost {
	ScreenSing& screen;
	Game& game;
	settings::Registry const& settings() const noexcept override { return *config.live; }
	sing::Stage const& state() const noexcept override { return *screen.m_stage; }
	void update(sing::StageUpdate const& request) override {
		request.apply({runtime(), TextRenderer{}, *screen.song(), screen.m_audio,
		               screen.m_database, game.getCurrentPlayList(), game.banners()});
	}
	void paint(sing::StagePass const& pass) override {
		pass.render({runtime(), TextRenderer{}, game.getWindow(), chart(), screen.m_backgrounds,
		             screen.m_audio, screen.m_database});
	}
	sing::VocalScoring scoring() noexcept override { return {screen.m_database.singers(), screen.song()->vocals}; }
	sing::TimerInputs timer_inputs() const noexcept override {
		return {state(), chart(), output(), settings(), screen.m_audio.inputs().count()};
	}
	explicit Host(ScreenSing& target): screen(target), game(target.getGame()) {}
	sing::Stage& runtime() noexcept override { return *screen.m_stage; }
	library::Chart const& chart() const noexcept override { return *screen.song(); }
	playback::Output const& output() const noexcept override { return screen.m_audio.output(); }
	void progress(rust::Str message, float value) override { game.loading(message, value); }
	bool camera_enabled() const noexcept override { return Webcam::enabled(); }
	sing::ChartLoad chart_load() noexcept override { return {*screen.song(), chartLocale()}; }
	void activate(rust::Str name) override { game.activateScreen(name); }
	void warning(rust::Str message) override { game.dialog(std::string(message)); }
	rust::String label(rust::Str name) const override { return _(std::string(name)); }
	void hide_logo() override { game.showLogo(false); }
	sing::MixInputs mix_inputs() noexcept override { return {runtime(), *screen.song(), output()}; }
	input::Router& router() noexcept override { return game.controllers->router(); }
	void join_hint(rust::Str message) override { game.banners().join_hint(message); }
	void play_instruments(double time) override {
		drawInstruments(game, runtime(), output(), chart(), time);
	}
	void add_instrument(input::Claim device) override {
		runtime().instruments().add(TextRenderer{}, output(), chart(), std::move(device));
	}
	bool empty_results() const override { return state().empty_results(screen.m_database.scores()); }
	profiles::SongScores song_scores() noexcept {
		return {screen.m_database, game.playing(), chartLocale(), settings()};
	}
	void mark_broken(bool broken) override { song_scores().mark_broken(broken); }
	bool post_scores() override { return song_scores().post_scores(); }
	void player_song() override { game.playing().begin_entry(); }
	settings::Item& setting(rust::Str name) override { return config[name]; }
	void flash(rust::Str key) override { game.flashSetting(key); }
	void leave() override { screen.exit(); }
	void reenter() override { screen.enter(); }
};

void ScreenSing::enter() {
	Host host(*this);
	try {
		sing::load_stage(host, TextRenderer{});
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
}

void ScreenSing::reloadGL() {
	m_stage->reload_screen(TextRenderer{}, *song());
}

void ScreenSing::exit() {
	try {
		m_stage->leave_song(TextRenderer{}, getGame().controllers->router(), m_database.singers(),
			*song(), m_audio, getGame().banners());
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
