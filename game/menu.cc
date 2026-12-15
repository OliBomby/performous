#include "menu.hh"

#include "game.hh"
#include "audio.hh"

settings::Item& MenuSettings::item(rust::Str binding) { return config[binding]; }
settings::Labels const& MenuSettings::labels() const noexcept { return configLabels(); }
void MenuSettings::language(rust::Str name) { TranslationEngine::setLanguage(std::string(name), true); }
void MenuSettings::reset_shaders() { game.getWindow().resetShaders(); }
void MenuSettings::save(bool system) {
	writeConfig(game, system);
	game.flashMessage(system ? _("Settings saved as system defaults.") : _("Settings saved."));
}
void MenuSettings::pause() { audio.toggle_pause(); }
void MenuSettings::activate(rust::Str name) { game.activateScreen(std::string(name)); }
void MenuSettings::finish() { game.finished(); }
