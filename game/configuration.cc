#include "configuration.hh"

#include "audio.hh"
#include "fs.hh"
#include "game.hh"
#include "i18n.hh"
#include "xmlreader.hh"
#include "performous-core/src/settings.rs.h"
#include "log.hh"

#include <fmt/format.h>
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
	auto pending = settings::pending_save(system);
	for (auto& [name, item] : config) {
		auto effect = pending->add(name, item, TranslationEngine::currentName());
		if (effect == settings::Effect::Restart) {
			SpdLogger::info(LogSystem::AUDIO, "Audio backend changed; will now restart audio subsystem.");
			auto& audio = game.getAudio();
			audio.restart();
			audio.playMusic(game, findFile("menu.ogg"), true);
		} else if (effect == settings::Effect::Language) {
			TranslationEngine::setLanguage(std::string(item.enum_name()), true);
		}
	}
	try {
		if (!pending->commit(IcuXmlDecoder{})) return;
		for (auto& elem: config) elem.second.value.make_system();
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
			config.insert_or_assign(std::move(name), settings::item(std::move(entry)));
		}
	}
}

void readConfig() {
	importSettings(settings::load_settings(IcuXmlDecoder{}));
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
