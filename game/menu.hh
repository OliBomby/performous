#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"
#include <cstddef>
#include <vector>

class Texture;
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

struct MenuOverlay final: menus::OverlayPainter {
	MenuOverlay(Window& w, ThemeInstrumentMenu& t, Texture* player = nullptr): window(w), theme(t), playerIcon(player) {}
	float line_height() const override;
	void backdrop(float width, float height) override;
	float label(Text, bool selected, float x, float y) override;
	void icon(std::array<float, 4> color, float x, float y, float height) override;
	void hint(Text, float bottom) override;

private:
	Window& window;
	ThemeInstrumentMenu& theme;
	Texture* playerIcon;
};
