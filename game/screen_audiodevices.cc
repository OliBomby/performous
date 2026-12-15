#include "screen_audiodevices.hh"

#include "audio.hh"
#include "configuration.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "i18n.hh"
#include "game.hh"

ScreenAudioDevices::ScreenAudioDevices(Game& game, devices::Session& audio):
  Screen(game), m_audio(audio), m_view(devices::device_screen(TextRenderer{})) {}

struct ScreenAudioDevices::Panel final: devices::Panel {
	ScreenAudioDevices& screen;
	Game& game;
	explicit Panel(ScreenAudioDevices& s): screen(s), game(s.getGame()) {}

	void notice(devices::Notice message) override {
		switch (message) {
			case devices::Notice::NoDevices: game.dialog(_("No audio devices found!")); break;
			case devices::Notice::Manual:
				game.dialog(_("It seems you have some manual configurations\nincompatible with this user interface.\nSaving these settings will override\nall existing audio device configuration.\nYour other options changes will be saved too."));
				break;
			case devices::Notice::Failed: game.dialog(_("Some devices failed to open!")); break;
		}
	}
	void intro() override { game.activateScreen("Intro"); }
	void pause() override { screen.m_audio.toggle_pause(); }
	settings::Item& preferences() override { return config["audio/devices"]; }
	void write() override { writeConfig(game, false); }
	void restart() override { restartAudio(screen.m_audio); }
	void music() override { screen.m_audio.menu_music(*config.live); }
	rust::Slice<devices::Route const> routes() const override { return screen.m_audio.inputs().routes(); }
};

#if 0 // Translation keys used in the Rust audio device screen
_("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults")
_("For advanced device configuration, use command line parameter --audio (use --audiohelp for details).")
#endif

void ScreenAudioDevices::enter() {
	Panel panel(*this);
	try { m_view->open(TextRenderer{}, panel, portaudio::apis(), configLabels()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::exit() {
	m_view->clear();
}

void ScreenAudioDevices::manageEvent(input::Action const& event) {
	Panel panel(*this);
	try { m_view->active().dispatch(panel, event.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::screenInput(desktop::ScreenInput const& event) {
	Panel panel(*this);
	try { m_view->active().key(panel, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::draw() {
	try { m_view->paint(TextRenderer{}, getGame().getWindow()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
