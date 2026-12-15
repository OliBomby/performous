#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"

class Game;

namespace devices { struct Session; }
struct MenuSettings final: menus::Preferences {
	Game& game;
	devices::Session& audio;
	MenuSettings(Game& g, devices::Session& a): game(g), audio(a) {}

	settings::Item& item(rust::Str binding) override;
	rust::String display(rust::Str binding) const override;
	void language(rust::Str binding) override;
	void reset_shaders() override;
	void save(bool system) override;
	void reset_paths(bool system) override;
	void pause() override;
	void activate(rust::Str name) override;
	void finish() override;
};
