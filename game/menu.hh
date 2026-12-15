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
void selectPlayerSong(Game& game, std::shared_ptr<Song> song);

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
