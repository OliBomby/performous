#pragma once

#include "performous-core/src/settings.rs.h"

#include <map>
#include <string>

using Config = std::map<std::string, settings::Item>;
extern Config config;

inline settings::Control& stringList(settings::Item& item) {
	item.check_list();
	return item.value;
}

inline std::string nativeText(rust::Slice<std::uint8_t const> bytes) {
	return {bytes.begin(), bytes.end()};
}

std::string displayValue(settings::Item const& item);

/** Read config schema and configuration from XML files **/
void readConfig();
void populateBackends(rust::Vec<rust::String> const& backendList);
void populateLanguages(rust::Slice<settings::Language const> languages);

class Game;
class Audio;

/** Write modified config options to user's or system-wide config XML **/
void writeConfig(Game &game, bool system = false);

extern rust::Vec<settings::Menu> configMenu;
