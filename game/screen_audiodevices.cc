#include "screen_audiodevices.hh"

#include "audio.hh"
#include "configuration.hh"
#include "controllers.hh"
#include "log.hh"
#include "microphones.hh"
#include "platform.hh"
#include "theme.hh"
#include "i18n.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

#include "analyzer.hh"
#include "performous-core/src/menu.rs.h"

int getBackend() {
	static std::string selectedBackend = Audio::backendConfig().getValue();
	return PaHostApiNameToHostApiTypeId(selectedBackend);
}


ScreenAudioDevices::ScreenAudioDevices(Game &game, std::string const& name, Audio& audio):
  Screen(game, name), m_audio(audio) {
	m_selector = std::make_unique<Texture>(findFile("device_selector.svg"));
	m_mic_icon = std::make_unique<Texture>(findFile("sing_pbox.svg"));
	m_pdev_icon = std::make_unique<Texture>(findFile("icon_pdev.svg"));
}

void ScreenAudioDevices::enter() {
	int bend = getBackend();
	SpdLogger::debug(LogSystem::AUDIO, "Entering Audio Devices... detected backend={}", bend);
	m_theme = std::make_unique<ThemeAudioDevices>();
	PaHostApiTypeId backend = PaHostApiTypeId(bend);
	portaudio::AudioDevices ads(backend);
	rust::Vec<devices::Device> available;
	for (auto const& d: ads.devices)
		available.push_back({d.idx, d.index, rust::String(d.name), rust::String(d.flex), d.in, d.out});
	rust::Vec<rust::String> colors;
	for (auto const& color: getMicrophoneConfig()) colors.emplace_back(color.first);
	m_assignment = devices::assignment(std::move(available), std::move(colors));
	if (ads.devices.empty()) {
		getGame().dialog(_("No audio devices found!"));
		getGame().activateScreen("Intro");
		return;
	}
	if (!config["audio/devices"].isDefault()) {
		rust::Vec<rust::String> lines;
		for (auto const& line: config["audio/devices"].sl()) lines.emplace_back(line);
		if (m_assignment->incompatible({lines.data(), lines.size()}))
			getGame().dialog(
				_("It seems you have some manual configurations\nincompatible with this user interface.\nSaving these settings will override\nall existing audio device configuration.\nYour other options changes will be saved too."));
	}
	load();
	float s = m_assignment->grid().width;
	m_mic_icon->dimensions.fixedWidth(s);
	m_pdev_icon->dimensions.fixedWidth(s);
}

void ScreenAudioDevices::exit() {
	m_theme.reset();
}

void ScreenAudioDevices::manageEvent(input::NavEvent const& event) {
	switch (m_assignment->navigate(event.button)) {
		case devices::Action::Idle: break;
		case devices::Action::Cancel: getGame().activateScreen("Intro"); break;
		case devices::Action::Pause: m_audio.togglePause(); break;
		case devices::Action::Save:
			if (save()) getGame().activateScreen("Intro");
			break;
	}
}

void ScreenAudioDevices::manageEvent(SDL_Event event) {
	if (event.type != SDL_KEYDOWN || m_assignment->grid().rows.empty()) return;
	auto const& key = event.key.keysym;
	auto cmd = menus::settings_key(menus::Style::Audio, 0, key.scancode, key.mod, Platform::shortcutModifier());
	if (cmd.action == menus::Shortcut::Reset) {
		config["audio/devices"].reset(cmd.system);
		save(true);
	}
}

void ScreenAudioDevices::draw() {
	auto& window = getGame().getWindow();

	m_theme->bg.draw(window);
	auto const& grid = m_assignment->grid();
	if (grid.rows.empty()) return;
	m_theme->device_bg.dimensions.stretch(0.45f * 2.15f, m_mic_icon->dimensions.h() * 0.9f).middle();
	m_selector->dimensions.stretch(m_mic_icon->dimensions.w() * 1.75f, m_mic_icon->dimensions.h() * 1.75f);
	for (auto const& row: grid.rows) {
		m_theme->device_bg.dimensions.center(row.y);
		m_theme->device_bg.draw(window);
		ColorTrans c(window, Color::alpha(row.alpha));
		m_theme->device.dimensions.middle(grid.text_x).center(row.y);
		m_theme->device.draw(window, std::string(row.label));
	}
	for (auto const& channel: grid.channels) {
		auto& icon = channel.output ? *m_pdev_icon : *m_mic_icon;
		ColorTrans c(window, getMicrophoneColor(std::string(channel.name)));
		icon.dimensions.middle(channel.x).center(channel.y);
		icon.draw(window);
		if (channel.selected)
			m_selector->dimensions.middle(icon.dimensions.xc()).center(icon.dimensions.yc());
	}
	m_selector->draw(window);
	// Key help
	m_theme->comment_bg.dimensions.stretch(1.0f, 0.025f).middle().screenBottom(-0.054f);
	m_theme->comment_bg.draw(window);
	m_theme->comment.dimensions.left(-0.48f).screenBottom(-0.067f);
	m_theme->comment.draw(window, _("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults"));
	// Additional info
	m_theme->comment_bg.dimensions.middle().screenBottom(-0.01f);
	m_theme->comment_bg.draw(window);
	m_theme->comment.dimensions.left(-0.48f).screenBottom(-0.023f);
	m_theme->comment.draw(window, _("For advanced device configuration, use command line parameter --audio (use --audiohelp for details)."));
}

bool ScreenAudioDevices::load() {
	std::vector<devices::Route> open;
	for (auto const& device: m_audio.devices()) {
		if (device.isOutput()) open.push_back({device.dev, "OUT"});
		for (auto const* mic: device.mics)
			if (mic) open.push_back({device.dev, rust::String(mic->getId())});
	}
	return m_assignment->load({open.data(), open.size()});
}

bool ScreenAudioDevices::save(bool skip_ui_config) {
	if (!skip_ui_config) {
		ConfigItem::StringList lines;
		for (auto const& line: m_assignment->config()) lines.emplace_back(std::string(line));
		config["audio/devices"].sl() = std::move(lines);
	}
	writeConfig(getGame(), false);
	m_audio.restart();
	m_audio.playMusic(getGame(), findFile("menu.ogg"), true);
	bool ok = load();
	if (!ok) getGame().dialog(_("Some devices failed to open!"));
	return ok;
}
