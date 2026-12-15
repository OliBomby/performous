#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <exception>
#include <functional>
#include <memory>
#include <stdexcept>
#include <utility>

namespace textures {
	struct Raster;
	struct SvgBounds;
	struct Svg {
		virtual ~Svg() = default;
		virtual bool view_box(double& width, double& height) const noexcept = 0;
		virtual void rasterize(SvgBounds const&, float factor, Raster&) const = 0;
	};
	// Keep the original exception (including non-standard exceptions) on
	// the native side until Rust has finished dispatching the batch.
	struct Upload {
		using Apply = std::function<void(Raster&)>;
		explicit Upload(Apply f): callback(std::move(f)) {}
		bool invoke(Raster& frame) noexcept {
			try {
				callback(frame);
				return true;
			} catch (...) {
				failure = std::current_exception();
				return false;
			}
		}
		void rethrow() const { std::rethrow_exception(failure); }
	private:
		Apply callback;
		std::exception_ptr failure;
	};
	using Bytes = rust::Slice<std::uint8_t const>;
#ifdef PERFORMOUS_CORE_ONLY
	inline std::unique_ptr<Svg> open_svg(Bytes, SvgBounds&) { throw std::runtime_error("Missing SVG renderer"); }
	inline void decode_jpeg(Bytes, Bytes, Raster&) { throw std::runtime_error("Missing JPEG decoder"); }
	inline bool webp_info(Bytes, int&, int&) { return false; }
	inline bool webp_rgba(Bytes, rust::Slice<std::uint8_t>, int) { return false; }
	inline void unsupported_image(Bytes, Raster&) { throw std::runtime_error("Unknown image file format"); }
#else
	std::unique_ptr<Svg> open_svg(Bytes path, SvgBounds& bounds);
	void decode_jpeg(Bytes path, Bytes data, Raster& frame);
	bool webp_info(Bytes data, int& width, int& height);
	bool webp_rgba(Bytes data, rust::Slice<std::uint8_t> pixels, int stride);
	void unsupported_image(Bytes path, Raster& frame);
#endif
}
