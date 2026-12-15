#include "menu.hh"

#include "game.hh"
#include "audio.hh"
#include "texture.hh"
#include "theme.hh"

settings::Item& MenuSettings::setting(std::size_t binding) const {
	if (!bindings) throw std::logic_error("No configuration page selected");
	return *bindings->at(binding);
}

settings::Item& MenuSettings::item(std::size_t binding) { return setting(binding); }
rust::String MenuSettings::display(std::size_t binding) const { return displayValue(setting(binding)); }
void MenuSettings::language(std::size_t binding) { TranslationEngine::setLanguage(displayValue(setting(binding)), true); }
void MenuSettings::reset_shaders() { game.getWindow().resetShaders(); }
void MenuSettings::save(bool system) {
	writeConfig(game, system);
	game.flashMessage(system ? _("Settings saved as system defaults.") : _("Settings saved."));
}
void MenuSettings::reset_paths(bool system) {
	config["paths/songs"].restore(system);
	config["paths/system"].restore(system);
}
void MenuSettings::pause() { audio.toggle_pause(); }
void MenuSettings::activate(rust::Str name) { game.activateScreen(std::string(name)); }
void MenuSettings::finish() { game.finished(); }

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
