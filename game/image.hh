#pragma once

#include "fs.hh"
#include "performous-core/src/image.rs.h"
#include "performous-core/src/textures.rs.h"

#include <string>

using ImageType = images::Kind;
ImageType getImageType(fs::path const& path);
std::string getImageMimeType(fs::path const& path);

void loadPNG(textures::Raster& bitmap, fs::path const& filename);
void loadJPEG(textures::Raster& bitmap, fs::path const& filename);
void loadWEBP(textures::Raster& bitmap, fs::path const& filename);

