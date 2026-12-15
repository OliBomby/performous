#include "configuration.hh"

#include "audio.hh"
#include "fs.hh"
#include "game.hh"
#include "i18n.hh"
#include "xmlreader.hh"
#include "performous-core/src/settings.rs.h"
#include "log.hh"

#include <stdexcept>
#include <string>

namespace {
	rust::String backendLabel(settings::Item const& item) {
		static settings::BackendChoice choice{};
		auto id = choice.resolve(item);
		int index = Pa_HostApiTypeIdToHostApiIndex(PaHostApiTypeId(id));
		auto info = index >= 0 ? Pa_GetHostApiInfo(index) : nullptr;
		return choice.backend_label(index, info != nullptr, info ? info->name : "");
	}
}

void writeConfig(Game& game, bool system) {
	auto pending = settings::pending_save(system);
	for (auto& [name, item] : config) {
		auto effect = item.collect(*pending, name, TranslationEngine::currentName());
		if (effect == settings::Effect::Restart) {
			SpdLogger::info(LogSystem::AUDIO, "Audio backend changed; will now restart audio subsystem.");
			auto& audio = game.getAudio();
			audio.restart();
			audio.playMusic(game, findFile("menu.ogg"), true);
		} else if (effect == settings::Effect::Language) {
			TranslationEngine::setLanguage(item.getEnumName(), true);
		}
	}
	try {
		if (!pending->commit(IcuXmlDecoder{})) return;
		for (auto& elem: config) elem.second.makeSystem();
		pending->remove_override();
	} catch (rust::Error const& e) {
		throw std::runtime_error(e.what());
	}
}

rust::Vec<settings::Menu> configMenu;

namespace {
	void importSettings(settings::DocumentData data) {
		configMenu = std::move(data.menus);
		for (auto& entry: data.items) {
			std::string name(entry.name);
			auto& item = config[name];
			item = ConfigItem(std::move(entry));
			if (name == "audio/backend") item.setGetValueFunction(backendLabel);
		}
	}
}

void readConfig() {
	importSettings(settings::load_settings(IcuXmlDecoder{}));
	PathCache::pathInit();
	auto& theme = config["game/theme"];
	theme.ui();
	theme.live().install_themes();
}

void populateBackends(rust::Vec<rust::String> const& names) {
	auto& backend = config["audio/backend"];
	backend.ui();
	backend.live().add_backends({names.data(), names.size()});
	backend.live().select_initial(backend.getValue());
}

void populateLanguages(rust::Slice<settings::Language const> languages) {
	auto& language = config["game/language"];
	language.ui();
	language.live().install_languages(languages);
}
