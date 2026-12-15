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

#if 0 // Translation keys selected by the Rust settings formatter.
_("Enabled") _("Disabled")
#endif

Config config;

settings::Labels const& configLabels() {
	struct Host final : settings::Labels {
		rust::Vec<std::uint8_t> translate(rust::Slice<std::uint8_t const> key) const override {
			auto value = _(nativeText(key));
			rust::Vec<std::uint8_t> bytes;
			bytes.reserve(value.size());
			for (auto c: value) bytes.push_back(static_cast<std::uint8_t>(c));
			return bytes;
		}
		rust::String item_count(std::size_t count) const override {
			return fmt::format(_("{:d} items"), count);
		}
		settings::BackendName backend(std::int32_t id) const override {
			int index = portaudio::apis().lookup(id).index;
			auto info = index >= 0 ? Pa_GetHostApiInfo(index) : nullptr;
			return {index, info != nullptr, info ? info->name : ""};
		}
	};
	static Host const host;
	return host;
}

std::string displayValue(settings::Item const& item) {
	try {
		auto bytes = item.label(configLabels());
		return {bytes.begin(), bytes.end()};
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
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
