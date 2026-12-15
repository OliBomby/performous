#include "screen_audiodevices.hh"

#include "audio.hh"
#include "configuration.hh"
#include "controllers.hh"
#include "log.hh"
#include "opengl_text.hh"
#include "i18n.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

#include <unordered_set>

ScreenAudioDevices::ScreenAudioDevices(Game& game, devices::Session& audio):
  Screen(game), m_audio(audio) {
	m_selector = std::make_unique<Texture>(findFile("device_selector.svg"));
	m_mic_icon = std::make_unique<Texture>(findFile("sing_pbox.svg"));
	m_pdev_icon = std::make_unique<Texture>(findFile("icon_pdev.svg"));
}

struct ScreenAudioDevices::Panel final: devices::Panel {
	ScreenAudioDevices& screen;
	Game& game;
	Window& window;
	notegraph::AudioDevicesTheme& theme;
	explicit Panel(ScreenAudioDevices& s): screen(s), game(s.getGame()), window(game.getWindow()), theme(*s.m_theme) {}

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

	void background() override { theme.bg->draw(window); }
	devices::Areas areas() const override {
		return {screen.m_mic_icon->dimensions, screen.m_pdev_icon->dimensions,
			theme.device_bg->dimensions, screen.m_selector->dimensions};
	}
	void size_icons(textures::Layout const& mic, textures::Layout const& output) override {
		screen.m_mic_icon->dimensions = mic;
		screen.m_pdev_icon->dimensions = output;
	}
	void row(devices::Row const& row, float x, textures::Layout const& area) override {
		theme.device_bg->dimensions = area;
		theme.device_bg->draw(window);
		ColorTrans c(window, Color::alpha(row.alpha));
		theme.device.dimensions.centered(x, row.y);
		theme.device.draw(TextRenderer{}, window, std::string(row.label));
	}
	void icon(bool output, vocals::StarColor tint, textures::Layout const& area) override {
		auto& icon = output ? *screen.m_pdev_icon : *screen.m_mic_icon;
		ColorTrans c(window, Color(tint.r, tint.g, tint.b, tint.a));
		icon.dimensions = area;
		icon.draw(window);
	}
	void selector(textures::Layout const& area) override {
		screen.m_selector->dimensions = area;
		screen.m_selector->draw(window);
	}
	void help() override {
		// Key help
		theme.comment_bg->dimensions.stretch(1.0f, 0.025f).middle(0.0f).screen_bottom(-0.054f);
		theme.comment_bg->draw(window);
		theme.comment.dimensions.left_at(-0.48f).screen_bottom(-0.067f);
		theme.comment.draw(TextRenderer{}, window, _("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults"));
		// Additional info
		theme.comment_bg->dimensions.middle(0.0f).screen_bottom(-0.01f);
		theme.comment_bg->draw(window);
		theme.comment.dimensions.left_at(-0.48f).screen_bottom(-0.023f);
		theme.comment.draw(TextRenderer{}, window, _("For advanced device configuration, use command line parameter --audio (use --audiohelp for details)."));
	}
};

void ScreenAudioDevices::enter() {
	// This panel keeps the backend selected on its first visit.
	static auto const selected = displayValue(config["audio/backend"]);
	int bend;
	try { bend = devices::backend(selected); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	SpdLogger::debug(LogSystem::AUDIO, "Entering Audio Devices... detected backend={}", bend);
	m_theme = std::make_unique<notegraph::AudioDevicesTheme>(notegraph::audio_devices_theme(TextRenderer{}));
	auto detected = devices::detect(portaudio::apis(), bend);
	// The native hash iteration order determines the columns on this platform.
	std::unordered_set<std::string> order;
	for (auto const& name: microphone::mic_names()) order.emplace(std::string(name));
	rust::Vec<rust::String> colors;
	for (auto const& name: order) colors.emplace_back(name);
	m_assignment = devices::assignment(std::move(detected), std::move(colors));
	Panel panel(*this);
	try { m_assignment->enter(panel); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenAudioDevices::exit() {
	m_theme.reset();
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
	Panel panel(*this);
	try { m_assignment->paint(panel, virtH()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
