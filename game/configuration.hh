#pragma once

#include "performous-core/src/settings.rs.h"

#include <utility>
#include <string>

// The installed registry retains every binding for the desktop lifetime.
struct Config {
	rust::Box<settings::Registry> live = settings::registry();
	settings::Item& operator[](rust::Str name) const { return *live->setting(name); }
	void swap(Config& other) { std::swap(live, other.live); }
};
extern Config config;

inline settings::Control& stringList(settings::Item& item) {
	item.check_list();
	return item.value;
}

inline std::string nativeText(rust::Slice<std::uint8_t const> bytes) {
	return {bytes.begin(), bytes.end()};
}

settings::Labels const& configLabels();
std::string displayValue(settings::Item const& item);

/** Read config schema and configuration from XML files **/
void readConfig();
void populateBackends(rust::Vec<rust::String> const& backendList);
void populateLanguages(rust::Slice<settings::Language const> languages);

class Game;

/** Write modified config options to user's or system-wide config XML **/
void writeConfig(Game &game, bool system = false);
