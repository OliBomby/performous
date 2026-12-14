#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <stdexcept>

namespace textures {
	struct Raster;
#ifdef PERFORMOUS_CORE_ONLY
	inline void decode_texture(rust::Slice<std::uint8_t const>, Raster&) {
		throw std::runtime_error("Loading textures requires the Performous desktop build");
	}
#else
	void decode_texture(rust::Slice<std::uint8_t const> path, Raster& frame);
#endif
}
