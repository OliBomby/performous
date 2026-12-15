#pragma once

#include "stagehost.hh"
#include <memory>

class Game;
namespace assets { struct Backgrounds; }

std::unique_ptr<sing::StageHost> makeStage(Game&, highscores::Store&, assets::Backgrounds&);
