#include "screen_audiodevices.hh"

#include "audio.hh"
#include "configuration.hh"
#include "controllers.hh"
#include "log.hh"
#include "opengl_text.hh"
#include "i18n.hh"
#include "game.hh"

#include <unordered_set>

ScreenAudioDevices::ScreenAudioDevices(Game& game, devices::Session& audio):
  Screen(game), m_audio(audio), m_art(devices::panel_art(TextRenderer{})) {}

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
	bool defaults() const override { return config["audio/devices"].at_default(false); }
	settings::Control& preferences() override { return stringList(config["audio/devices"]); }
	void reset(bool system) override { config["audio/devices"].restore(system); }
	void write() override { writeConfig(game, false); }
	void restart() override { restartAudio(screen.m_audio); }
	void music() override { playTheme(screen.m_audio, findFile("menu.ogg"), true); }
	rust::Slice<devices::Route const> routes() const override { return screen.m_audio.inputs().routes(); }
};

#if 0 // Translation keys used in the Rust audio device screen
_("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults")
_("For advanced device configuration, use command line parameter --audio (use --audiohelp for details).")
#endif

void ScreenAudioDevices::enter() {
	// This panel keeps the backend selected on its first visit.
	static auto const selected = displayValue(config["audio/backend"]);
	int bend;
	try { bend = devices::backend(selected); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	SpdLogger::debug(LogSystem::AUDIO, "Entering Audio Devices... detected backend={}", bend);
	m_art->load_theme(TextRenderer{});
	auto detected = devices::detect(portaudio::apis(), bend);
	// The native hash iteration order determines the columns on this platform.
	std::unordered_set<std::string> order;
	for (auto const& name: microphone::mic_names()) order.emplace(std::string(name));
	rust::Vec<rust::String> colors;
	for (auto const& name: order) colors.emplace_back(name);
	m_assignment = devices::assignment(std::move(detected), std::move(colors));
	Panel panel(*this);
	try {
		m_assignment->enter(panel);
		m_art->size_icons(TextRenderer{}, *m_assignment);
	}
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::exit() {
	m_art->clear();
}

void ScreenAudioDevices::manageEvent(input::Action const& event) {
	Panel panel(*this);
	try { m_assignment->dispatch(panel, event.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::screenInput(desktop::ScreenInput const& event) {
	Panel panel(*this);
	try { m_assignment->key(panel, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::draw() {
	try { m_art->paint(TextRenderer{}, getGame().getWindow(), *m_assignment); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
