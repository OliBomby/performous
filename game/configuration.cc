#include "configuration.hh"

#include "audio.hh"
#include "fs.hh"
#include "game.hh"
#include "i18n.hh"
#include "xmlreader.hh"
#include "performous-core/src/settings.rs.h"
#include "log.hh"
#include "screen_intro.hh"
#include "util.hh"

#include <fmt/format.h>

#include <map>
#include <stdexcept>
#include <string>

// These are set in readConfig, once the paths have been bootstrapped.
fs::path systemConfFile;
fs::path userConfFile;

namespace {
	std::string getValue_language(ConfigItem const& item) {
		unsigned short autoLanguageType = 1337;
		unsigned short val = LanguageToLanguageId(item.getEnumName()); // In the case of the language, val is the real value while m_value is the enum case for its cosmetic name.
		std::string languageName = (val != autoLanguageType) ? item.getEnumName() : "Auto";
		return languageName;
	}
	std::string getValue_audio_backend(ConfigItem const& item) {
		if (item.getName() != "audio/backend")
			throw std::logic_error("getValue_audio_backend: item must be 'audio/backend' but is '" + item.getName() + "'");

		static int val = std::get<unsigned short>(item.value());
		if (val != std::get<unsigned short>(item.value()))
			val = PaHostApiNameToHostApiTypeId(item.getEnumName()); // In the case of the audio backend, val is the real value while m_value is the enum case for its cosmetic name.
		int hostApi = Pa_HostApiTypeIdToHostApiIndex(PaHostApiTypeId(val));
		std::string bendInfo{"Trying the selected Portaudio backend..."};
		if (val != portaudio::AutoBackendType) {
			fmt::format_to(std::back_inserter(bendInfo), " found at index: {}", hostApi);
		}
		else {
			bendInfo.append(" not found; but this is normal if 'Auto' is selected."); // Auto is not a real PaHostApiTypeId, so it will always return paHostApiNotFound
		}
		SpdLogger::info(LogSystem::AUDIO, bendInfo);
		auto const* info = hostApi >= 0 ? Pa_GetHostApiInfo(hostApi) : nullptr;
		if (info || val == portaudio::AutoBackendType) {
			std::string backendName = (val != portaudio::AutoBackendType) ? info->name : "Auto";
			SpdLogger::info(LogSystem::AUDIO, "Currently selected audio backend is: {}", backendName);
			return backendName;
		}
		else {
			SpdLogger::warn(LogSystem::AUDIO, "Currently selected audio backend is unavailable on this system, will default to Auto.");
			return "Auto";
		}
	}
}

void writeConfig(Game& game, bool system) {
	std::vector<settings::Output> values;
	for (auto& elem : config) {
		ConfigItem& item = elem.second;
		auto const name = elem.first;
		auto const type = item.getType();

		if (item.isDefault(system) && name != "audio/backend" && name != "graphic/stereo3d") {
			continue; // No need to save settings with default values
		}

		settings::Output entry{};
		entry.name = name;
		entry.kind = type;
		if (name == "audio/backend") {
			std::string currentBackEnd = Audio::backendConfig().getOldValue();
			int oldValue = PaHostApiNameToHostApiTypeId(currentBackEnd);
			int newValue = PaHostApiNameToHostApiTypeId(item.getEnumName());
			if (currentBackEnd != item.getEnumName() && !currentBackEnd.empty()) {
				entry.value.numeric = newValue;
				SpdLogger::info(LogSystem::AUDIO, "Audio backend changed; will now restart audio subsystem.");
				Audio::backendConfig().selectEnum(item.getEnumName());

				auto& audio = game.getAudio();

				audio.restart();
				audio.playMusic(game, findFile("menu.ogg"), true); // Start music again
			}
			else {
				entry.value.numeric = oldValue;
			}
		}
		else if (name == "game/language") {
			auto currentLanguageStr = TranslationEngine::getCurrentLanguage().second;
			auto newLanguagestr = item.getEnumName();
			auto currentLanguageId = LanguageToLanguageId(currentLanguageStr);
			auto newLanguageId = LanguageToLanguageId(newLanguagestr);
			if ((newLanguagestr == "Auto" || currentLanguageId != newLanguageId) && !config["game/language"].getOldValue().empty()) {
				entry.value.numeric = newLanguageId;
				config["game/language"].selectEnum(newLanguagestr);
				TranslationEngine::setLanguage(newLanguagestr, true);
			}
			else {
				entry.value.numeric = currentLanguageId;
			}
		}
		else if (type == "int") entry.value.numeric = item.i();
		else if (type == "uint") entry.value.numeric = item.ui();
		else if (type == "bool") entry.value.numeric = item.b();
		else if (type == "float") entry.value.numeric = item.f();
		else if (type == "string") entry.value.strings.push_back(rust::String(item.s()));
		else if (type == "string_list" || type == "option_list") {
			entry.selection = item.getSelection();
			auto const& options = type == "option_list" ? item.ol() : item.sl();
			entry.value.strings.reserve(options.size());
			for (auto const& option: options) entry.value.strings.push_back(rust::String(option));
		}
		values.push_back(std::move(entry));
	}
	fs::path const& conf = system ? systemConfFile : userConfFile;
	try {
		auto path = conf.u8string();
		settings::save({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()}, {values.data(), values.size()});
		if (!values.empty()) {
			SpdLogger::notice(LogSystem::CONFIG, "Configuration saved to file.");
			SpdLogger::info(LogSystem::CONFIG, "Configuration file path={}.", conf);
		}
		else {
			SpdLogger::notice(LogSystem::CONFIG, "Using default settings, no configuration file needed.");
		}
	}
	catch (...) {
		SpdLogger::error(LogSystem::CONFIG, "Configuration failed to save to path={}", conf);
		throw std::runtime_error("Unable to save " + conf.string());
	}
	if (!system) return;
	// Tell the items that we have changed the system default
	for (auto& elem : config) elem.second.makeSystem();
	// User config is no longer needed
	if (exists(userConfFile)) remove(userConfFile);
}

ConfigMenu configMenu;

namespace {
	void readLayer(settings::Settings& loader, fs::path const& file, settings::Layer layer) {
		if (!fs::exists(file)) {
			SpdLogger::info(LogSystem::CONFIG, "File not found={}, skipping.", file);
			return;
		}
		SpdLogger::info(LogSystem::CONFIG, "Parsing file={}", file);
		try {
			for (auto const& warning: loader.apply(readXmlText(file), layer))
				SpdLogger::warn(LogSystem::CONFIG, "{}", std::string(warning));
		} catch (std::exception const& e) {
			throw std::runtime_error(file.string() + ":" + e.what());
		}
	}

	std::vector<std::string> strings(rust::Vec<rust::String> const& list) {
		return {list.begin(), list.end()};
	}

	template <typename T>
	void limits(ConfigItem& item, settings::Entry const& e) {
		item.m_min = static_cast<T>(e.minimum);
		item.m_max = static_cast<T>(e.maximum);
		item.m_step = static_cast<T>(e.step);
		item.m_multiplier = static_cast<T>(e.multiplier);
		item.m_unit = std::string(e.unit);
	}

	void importSettings(settings::DocumentData const& data) {
		configMenu.clear();
		for (auto const& menu: data.menus)
			configMenu.push_back({std::string(menu.name), std::string(menu.short_desc), std::string(menu.long_desc), strings(menu.items)});
		for (auto const& e: data.items) {
			std::string name(e.name);
			std::string type(e.kind);
			auto& item = config[name];
			item.setName(name);
			item.setType(type);
			item.setDescription(std::string(e.short_desc));
			item.setLongDescription(std::string(e.long_desc));
			item.getEnum() = strings(e.labels);
			if (type == "uint") limits<unsigned short>(item, e);
			else if (type == "int") limits<int>(item, e);
			else if (type == "float") limits<float>(item, e);
			auto value = [&](settings::Value const& v) -> ConfigItem::Value {
				if (type == "bool") return v.numeric != 0.0;
				if (type == "uint") return static_cast<unsigned short>(v.numeric);
				if (type == "int") return static_cast<int>(v.numeric);
				if (type == "float") return static_cast<float>(v.numeric);
				if (type == "string") return std::string(v.strings.at(0));
				return strings(v.strings);
			};
			item.setFactoryDefaultValue(value(e.factory));
			item.setDefaultValue(value(e.system));
			item.setValue(value(e.current));
			if (name == "game/language") item.setGetValueFunction(getValue_language);
			else if (name == "audio/backend") item.setGetValueFunction(getValue_audio_backend);
		}
	}
}

unsigned short LanguageToLanguageId(std::string const& name) {
	return settings::language_id(name);
}

void readConfig() {
	// Find config schema
	fs::path schemaFile = PathCache::getSchemaFilename();
	systemConfFile = PathCache::getSysConfigDir() / "config.xml";
	userConfFile = PathCache::getConfigDir() / "config.xml";
	auto loader = settings::settings();
	readLayer(*loader, schemaFile, settings::Layer::Schema);
	readLayer(*loader, systemConfFile, settings::Layer::System);
	readLayer(*loader, userConfFile, settings::Layer::User);
	importSettings(loader->finish());
	PathCache::pathInit();
	// Populate themes
	ConfigItem& ci = config["game/theme"];
	for (auto const& theme : getThemes())
		ci.addEnum(theme);
	if (ci.ui() == 1337)
		ci.selectEnum("default");  // Select the default theme if nothing is selected
}

void populateBackends(const std::list<std::string>& backendList) {
	ConfigItem& backendConfig = config["audio/backend"];
	for (std::string const& backend : backendList) backendConfig.addEnum(backend);
	static std::string selectedBackend = std::string();
	selectedBackend = backendConfig.getValue();
	backendConfig.selectEnum(selectedBackend);
	backendConfig.setOldValue(backendConfig.getEnumName());
}

void populateLanguages(const std::map<std::string, std::string>& languages) {
	ConfigItem& languageConfig = config["game/language"];
	for (auto const& language : languages) {
		languageConfig.addEnum(language.second);
	}
	languageConfig.selectEnum(languageConfig.getValue());
	languageConfig.setOldValue(languageConfig.getEnumName());
}
