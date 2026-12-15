#pragma once

#include "fs.hh"

namespace textures { struct Raster; }

void loadSVG(textures::Raster& bitmap, fs::path const& filename, float factor);
