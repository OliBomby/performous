#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"
#include <cstddef>

class Texture;
class Game;
namespace notegraph { struct InstrumentMenuTheme; }
class Window;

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

struct MenuOverlay final: menus::OverlayPainter {
	MenuOverlay(Window& w, notegraph::InstrumentMenuTheme& t, Texture* player = nullptr): window(w), theme(t), playerIcon(player) {}
	float line_height() const override;
	void backdrop(float width, float height) override;
	float label(Text, bool selected, float x, float y) override;
	void icon(std::array<float, 4> color, float x, float y, float height) override;
	void hint(Text, float bottom) override;

private:
	Window& window;
	notegraph::InstrumentMenuTheme& theme;
	Texture* playerIcon;
};
