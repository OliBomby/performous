#include "menu.hh"

#include "platform.hh"
#include "game.hh"
#include "log.hh"
#include "texture.hh"
#include "theme.hh"

void menuSettingsKey(Game& game, menus::Style style, SDL_Event const& event, unsigned depth, ConfigItem* value) {
	if (event.type != SDL_KEYDOWN) return;
	auto const& key = event.key.keysym;
	auto cmd = menus::settings_key(style, depth, key.scancode, key.mod, Platform::defaults().modifier);
	switch (cmd.action) {
		case menus::Shortcut::Ignore: break;
		case menus::Shortcut::Reset:
			if (style == menus::Style::Paths) {
				config["paths/songs"].reset(cmd.system);
				config["paths/system"].reset(cmd.system);
			} else if (value) value->reset(cmd.system);
			break;
		case menus::Shortcut::Save:
			writeConfig(game, cmd.system);
			game.flashMessage(cmd.system ? _("Settings saved as system defaults.") : _("Settings saved."));
			break;
	}
}

void changeMenuValue(Game& game, ConfigItem& value, int direction) {
	auto const& name = value.getName();
	if (name == "audio/backend" || name == "graphic/stereo3d") value.setOldValue(value.getValue());
	if (direction > 0) ++value;
	else if (direction < 0) --value;

	if (name == "game/language") {
		TranslationEngine::setLanguage(config["game/language"].getValue(), true);
	} else if (name == "graphic/stereo3d") {
		try {
			SpdLogger::info(LogSystem::OPENGL, "Stereo 3D configuration changed, will reset shaders.");
			game.getWindow().resetShaders();
		} catch (std::exception const& e) {
			SpdLogger::error(LogSystem::OPENGL, "Stereo 3D disabled because shader creation failed. Exception={}", e.what());
			value.b() = false;
			throw;
		}
	}
}

void drawMenuOverlay(Window& window, ThemeInstrumentMenu& theme, Dimensions& dimensions,
	std::size_t count, std::size_t selected, std::string const& comment,
	std::function<std::string(std::size_t)> const& title,
	std::function<void(std::size_t, float, float)> const& icon) {
	auto panel = menus::overlay(dimensions.w(), theme.option_selected.h(), count);
	theme.bg.dimensions.middle().center().stretch(dimensions.w(), panel.height);
	theme.bg.draw(window);
	for (std::size_t i = 0; i < count; ++i) {
		auto name = title(i);
		auto& text = i == selected ? theme.option_selected : theme.getCachedOption(name);
		text.dimensions.middle(panel.x).center(panel.y);
		text.draw(window, name);
		if (icon) icon(i, panel.x, panel.y);
		panel.measure(text.w());
	}
	if (!comment.empty()) {
		theme.comment.dimensions.middle().screenBottom(icon ? -0.08f : -0.12f);
		theme.comment.draw(window, comment);
	}
	dimensions.stretch(panel.next_width, panel.height);
}
