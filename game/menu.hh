#pragma once

#include "configuration.hh"
#include "song_fwd.hh"
#include "performous-core/src/menu.rs.h"

#include <memory>

namespace assets { struct Backgrounds; }
class Database;
class Game;
class Songs;
class Screen;

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, Database& database, assets::Backgrounds& images, desktop::ScreenKind kind);
