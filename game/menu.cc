#include "menu.hh"

#include "game.hh"
#include "audio.hh"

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
