#pragma once

#include "configuration.hh"
#include "performous-core/src/menu.rs.h"
#include <cstddef>
#include <functional>
#include <string>

namespace textures { struct Layout; }
class Game;
class ThemeInstrumentMenu;
class Window;

void menuSettingsKey(Game& game, menus::Style style, desktop::ScreenInput const& event, unsigned depth = 0, ConfigItem* value = nullptr);
void changeMenuValue(Game& game, ConfigItem& value, int direction);

void drawMenuOverlay(Window& window, ThemeInstrumentMenu& theme, textures::Layout& dimensions,
	std::size_t count, std::size_t selected, std::string const& comment,
	std::function<std::string(std::size_t)> const& title,
	std::function<void(std::size_t, float, float)> const& icon = {});
