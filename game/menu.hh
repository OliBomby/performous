#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"
#include <cstddef>
#include <functional>
#include <string>
#include <vector>

namespace textures { struct Layout; }
class Game;
class ThemeInstrumentMenu;
class Window;

namespace devices { struct Session; }
struct MenuSettings final: menus::Preferences {
	Game& game;
	devices::Session& audio;
	std::vector<settings::Item*> const* bindings;
	MenuSettings(Game& g, devices::Session& a, std::vector<settings::Item*> const* values = nullptr):
		game(g), audio(a), bindings(values) {}

	settings::Item& item(std::size_t binding) override;
	rust::String display(std::size_t binding) const override;
	void language(std::size_t binding) override;
	void reset_shaders() override;
	void save(bool system) override;
	void reset_paths(bool system) override;
	void pause() override;
	void activate(rust::Str name) override;
	void finish() override;
private:
	settings::Item& setting(std::size_t binding) const;
};

void drawMenuOverlay(Window& window, ThemeInstrumentMenu& theme, textures::Layout& dimensions,
	std::size_t count, std::size_t selected, std::string const& comment,
	std::function<std::string(std::size_t)> const& title,
	std::function<void(std::size_t, float, float)> const& icon = {});
