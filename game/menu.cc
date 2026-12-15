#include "menu.hh"

#include "game.hh"
#include "graphic/color_trans.hh"
#include "graphic/text_renderer.hh"
#include "audio.hh"
#include "texture.hh"
#include "opengl_text.hh"

settings::Item& MenuSettings::item(rust::Str binding) { return config[binding]; }
rust::String MenuSettings::display(rust::Str binding) const { return displayValue(config[binding]); }
void MenuSettings::language(rust::Str binding) { TranslationEngine::setLanguage(displayValue(config[binding]), true); }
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

float MenuOverlay::line_height() const { return theme.option_selected.size.height; }

void MenuOverlay::backdrop(float width, float height) {
	theme.bg->dimensions.centered(0.0f, 0.0f).stretch(width, height);
	theme.bg->draw(window);
}

float MenuOverlay::label(Text text, bool selected, float x, float y) {
	if (!selected)
		return theme.options->draw_option(TextRenderer{}, window, text, textures::layout(0).centered(x, y), virtH());
	theme.option_selected.dimensions.centered(x, y);
	theme.option_selected.draw_bytes(TextRenderer{}, window, text);
	return theme.option_selected.size.width;
}

void MenuOverlay::icon(std::array<float, 4> color, float x, float y, float height) {
	if (!playerIcon) throw std::logic_error("Missing menu player icon");
	ColorTrans tint(window, Color(color[0], color[1], color[2], color[3]));
	playerIcon->dimensions.right_at(x).fixed_height(height).center(y);
	playerIcon->draw(window);
}

void MenuOverlay::hint(Text text, float bottom) {
	theme.comment.dimensions.middle(0.0f).screen_bottom(bottom);
	theme.comment.draw_bytes(TextRenderer{}, window, text);
}
