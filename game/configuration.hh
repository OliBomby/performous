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
void populateBackends(const std::list<std::string>& backendList);
void populateLanguages(const std::map<std::string, std::string>& languages);

class Game;
class Audio;

/** Write modified config options to user's or system-wide config XML **/
void writeConfig(Game &game, bool system = false);

unsigned short LanguageToLanguageId(const std::string& name);
extern rust::Vec<settings::Menu> configMenu;
