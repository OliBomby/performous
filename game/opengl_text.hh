#pragma once

#include "color.hh"
#include "graphic/text_renderer.hh"
#include "texture.hh"
#include <memory>
#include <string>
#include <vector>

/// Load custom fonts from current theme and data folders
void loadFonts();
float drawOption(Window&, notegraph::MenuLabels&, std::string const&, textures::Layout const& area);
