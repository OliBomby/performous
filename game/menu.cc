#include "menu.hh"

#include "game.hh"
#include "log.hh"
#include "texture.hh"
#include "theme.hh"

void menuSettingsKey(Game& game, menus::Style style, desktop::ScreenInput const& event, unsigned depth, ConfigItem* value) {
	if (!event.pressed) return;
	auto cmd = menus::settings_key(style, depth, event);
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
	auto effect = value.menuChange(direction);
	if (effect == settings::Effect::Language) {
		TranslationEngine::setLanguage(value.getValue(), true);
	} else if (effect == settings::Effect::Shaders) {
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

void drawMenuOverlay(Window& window, ThemeInstrumentMenu& theme, textures::Layout& dimensions,
	std::size_t count, std::size_t selected, std::string const& comment,
	std::function<std::string(std::size_t)> const& title,
	std::function<void(std::size_t, float, float)> const& icon) {
	auto panel = menus::overlay(dimensions.width, theme.option_selected.h(), count);
	theme.bg.dimensions.centered(0.0f, 0.0f).stretch(dimensions.width, panel.height);
	theme.bg.draw(window);
	for (std::size_t i = 0; i < count; ++i) {
		auto name = title(i);
		float width;
		if (i == selected) {
			theme.option_selected.dimensions.centered(panel.x, panel.y);
			theme.option_selected.draw(window, name);
			width = theme.option_selected.w();
		} else {
			width = drawOption(window, *theme.options, name, textures::layout(0).centered(panel.x, panel.y));
		}
		if (icon) icon(i, panel.x, panel.y);
		panel.measure(width);
	}
	if (!comment.empty()) {
		theme.comment.dimensions.middle(0.0f).screen_bottom(icon ? -0.08f : -0.12f);
		theme.comment.draw(window, comment);
	}
	dimensions.stretch(panel.next_width, panel.height);
}
