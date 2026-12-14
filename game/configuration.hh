#pragma once

#include "configitem.hh"
#include "performous-core/src/settings.rs.h"

#include <cstdint>
#include <map>
#include <string>
#include <vector>
#include <list>



using Config = ConfigItemMap;
extern Config config; ///< A global variable that contains all config items

/** Read config schema and configuration from XML files **/
void readConfig();
void populateBackends(rust::Vec<rust::String> const& backendList);
void populateLanguages(rust::Slice<settings::Language const> languages);

class Game;
class Audio;

/** Write modified config options to user's or system-wide config XML **/
void writeConfig(Game &game, bool system = false);

extern rust::Vec<settings::Menu> configMenu;
