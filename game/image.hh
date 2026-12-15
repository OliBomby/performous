#pragma once

#include "fs.hh"
#include "performous-core/src/image.rs.h"
#include "performous-core/src/textures.rs.h"

#include <string>

using ImageType = images::Kind;
ImageType getImageType(fs::path const& path);
