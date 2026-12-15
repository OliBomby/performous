#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <stdexcept>

namespace textures {
	struct Raster;
	using Bytes = rust::Slice<std::uint8_t const>;
#ifdef PERFORMOUS_CORE_ONLY
	inline void render_svg(Bytes, float, Raster&) { throw std::runtime_error("Missing SVG renderer"); }
	inline void decode_jpeg(Bytes, Bytes, Raster&) { throw std::runtime_error("Missing JPEG decoder"); }
	inline bool webp_info(Bytes, int&, int&) { return false; }
	inline bool webp_rgba(Bytes, rust::Slice<std::uint8_t>, int) { return false; }
	inline void unsupported_image(Bytes, Raster&) { throw std::runtime_error("Unknown image file format"); }
#else
	void render_svg(Bytes path, float factor, Raster& frame);
	void decode_jpeg(Bytes path, Bytes data, Raster& frame);
	bool webp_info(Bytes data, int& width, int& height);
	bool webp_rgba(Bytes data, rust::Slice<std::uint8_t> pixels, int stride);
	void unsupported_image(Bytes path, Raster& frame);
#endif
}
