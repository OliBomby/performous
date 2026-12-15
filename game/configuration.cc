#include "configuration.hh"

#include "audio.hh"
#include "fs.hh"
#include "game.hh"
#include "i18n.hh"
#include "xmlreader.hh"
#include "performous-core/src/settings.rs.h"

#include <fmt/format.h>
#include <stdexcept>
#include <string>

namespace {
	rust::String backendLabel(settings::Item const& item) {
		static settings::BackendChoice choice{};
		auto id = choice.resolve(item);
		int index = portaudio::apis().lookup(id).index;
		auto info = index >= 0 ? Pa_GetHostApiInfo(index) : nullptr;
		return choice.backend_label(index, info != nullptr, info ? info->name : "");
	}
}

Config config;

std::string displayValue(settings::Item const& item) {
	if (item.name == "audio/backend") return std::string(backendLabel(item));
	using settings::DisplayMode;
	try {
		auto display = item.display();
		switch (display.mode) {
			case DisplayMode::Enabled: return _("Enabled");
			case DisplayMode::Disabled: return _("Disabled");
			case DisplayMode::Count: return fmt::format(_("{:d} items"), item.value.text.size());
			case DisplayMode::Number: return std::string(display.bytes.begin(), display.bytes.end()) + _(std::string(item.unit));
			case DisplayMode::Literal: return {display.bytes.begin(), display.bytes.end()};
		}
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
	throw std::logic_error("Invalid config display mode");
}

void writeConfig(Game& game, bool system) {
	struct Host final: settings::SaveHost {
		Game& game;
		explicit Host(Game& g): game(g) {}
		settings::Item& setting(rust::Str name) override { return config[name]; }
		rust::String language() const override { return TranslationEngine::currentName(); }
		void change_language(rust::Str name) override { TranslationEngine::setLanguage(std::string(name), true); }
		void restart_audio() override {
			auto& audio = game.getAudio();
			restartAudio(audio);
			playTheme(audio, findFile("menu.ogg"), true);
		}
	} host(game);
	try { config.live->store(system, host, IcuXmlDecoder{}); }
	catch (rust::Error const& e) { throw std::runtime_error(e.what()); }
}

void readConfig() {
	config.live->load(IcuXmlDecoder{});
	PathCache::pathInit();
	auto& theme = config["game/theme"];
	theme.ui();
	theme.install_themes();
}

void populateBackends(rust::Vec<rust::String> const& names) {
	auto& backend = config["audio/backend"];
	backend.ui();
	backend.add_backends({names.data(), names.size()});
	backend.select_initial(displayValue(backend));
}

void populateLanguages(rust::Slice<settings::Language const> languages) {
	auto& language = config["game/language"];
	language.ui();
	language.install_languages(languages);
}
