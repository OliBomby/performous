#include "screen_sing.hh"

#include "game.hh"
#include "performous-core/src/sing.rs.h"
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

struct ScreenSing final: sing::StageHost {
	Game& game;
	devices::Session& m_audio;
	highscores::Store& m_database;
	assets::Backgrounds& m_backgrounds;
	rust::Box<sing::Stage> m_stage = sing::stage();

	ScreenSing(Game& owner, highscores::Store& database, assets::Backgrounds& images):
	  game(owner), m_audio(owner.getAudio()), m_database(database), m_backgrounds(images) {}

	SongPtr const& song() const noexcept { return game.playing().stage_song(); }
	settings::Registry const& settings() const noexcept override { return *config.live; }
	sing::Stage const& state() const noexcept override { return *m_stage; }
	void update(sing::StageUpdate const& request) override {
		request.apply({runtime(), TextRenderer{}, *song(), m_audio,
		               m_database, game.getCurrentPlayList(), game.banners()});
	}
	void paint(sing::StagePass const& pass) override {
		pass.render({runtime(), TextRenderer{}, game.getWindow(), chart(), m_backgrounds,
		             m_audio, m_database});
	}
	sing::VocalScoring scoring() noexcept override { return {m_database.singers(), song()->vocals}; }
	sing::TimerInputs timer_inputs() const noexcept override {
		return {state(), chart(), output(), settings(), m_audio.inputs().count()};
	}
	sing::Stage& runtime() noexcept override { return *m_stage; }
	library::Chart const& chart() const noexcept override { return *song(); }
	playback::Output const& output() const noexcept override { return m_audio.output(); }
	void progress(rust::Str message, float value) override { game.loading(message, value); }
	bool camera_enabled() const noexcept override { return Webcam::enabled(); }
	sing::ChartLoad chart_load() noexcept override { return {*song(), chartLocale()}; }
	void activate(rust::Str name) override { game.activateScreen(name); }
	void warning(rust::Str message) override { game.dialog(std::string(message)); }
	rust::String label(rust::Str name) const override { return _(std::string(name)); }
	void hide_logo() override { game.banners().show_logo(false); }
	sing::MixInputs mix_inputs() noexcept override { return {runtime(), *song(), output()}; }
	input::Router& router() noexcept override { return game.controllers->router(); }
	void join_hint(rust::Str message) override { game.banners().join_hint(message); }
	void play_instruments(double time) override {
		drawInstruments(game, runtime(), output(), chart(), time);
	}
	void add_instrument(input::Claim device) override {
		runtime().instruments().add(TextRenderer{}, output(), chart(), std::move(device));
	}
	bool empty_results() const override { return state().empty_results(m_database.scores()); }
	profiles::SongScores song_scores() noexcept {
		return {m_database, game.playing(), chartLocale(), settings()};
	}
	void mark_broken(bool broken) override { song_scores().mark_broken(broken); }
	bool post_scores() override { return song_scores().post_scores(); }
	void player_song() override { game.playing().begin_entry(); }
	settings::Item& setting(rust::Str name) override { return config[name]; }
	void flash(rust::Str key) override { game.flashSetting(key); }
	void leave() override {
		m_stage->leave_song(TextRenderer{}, game.controllers->router(), m_database.singers(),
			*song(), m_audio, game.banners());
	}
	void reenter() override { sing::load_stage(*this); }
};

std::unique_ptr<sing::StageHost> makeStage(Game& game, highscores::Store& database, assets::Backgrounds& images) {
	return std::make_unique<ScreenSing>(game, database, images);
}
