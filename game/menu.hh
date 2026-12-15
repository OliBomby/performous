#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"

#include <memory>

class Game;
class Songs;
class Screen;

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, desktop::ScreenKind kind);

namespace devices { struct Session; }
struct MenuSettings final: menus::Preferences {
	Game& game;
	devices::Session& audio;
	MenuSettings(Game& g, devices::Session& a): game(g), audio(a) {}

	settings::Item& item(rust::Str binding) override;
	settings::Labels const& labels() const noexcept override;
	void language(rust::Str name) override;
	void reset_shaders() override;
	void save(bool system) override;
	void pause() override;
	void activate(rust::Str name) override;
	void finish() override;
};
