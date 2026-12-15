#pragma once

#include "configuration.hh"
#include "song_fwd.hh"
#include "performous-core/src/menu.rs.h"

#include <memory>

namespace assets { struct Backgrounds; }
namespace highscores { struct Store; }
class Game;
class Songs;
class Screen;

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, highscores::Store& database, assets::Backgrounds& images, desktop::ScreenKind kind);
