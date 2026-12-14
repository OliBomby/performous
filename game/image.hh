#pragma once

#include "fs.hh"
#include "performous-core/src/image.rs.h"
#include "performous-core/src/textures.rs.h"
#include <cairo/cairo.h>

#include <algorithm>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>
#include <vector>

struct Bitmap {
	/// Largest accepted width or height. Keeps w * h * 4 well within 32 bits and rejects images from untrusted files that would exhaust memory.
	static constexpr unsigned maxDimension = 16384;
	rust::Vec<std::uint8_t> buf;  // Pixel data if owned by Bitmap
	unsigned char* ptr;  // Pixel data if owned by someone else
	unsigned width, height;
	float ar;  // Aspect ratio
	double timestamp;  // Used for video frames
	pix::Format fmt;
	bool linearPremul;  // Is the data linear RGB and premultiplied (as opposed to sRGB and non-premultiplied)
	bool bottomFirst;  // Upside-down (only used for taking screenshots)
	Bitmap(unsigned char* ptr = nullptr): ptr(ptr), width(), height(), ar(), timestamp(), fmt(pix::Format::CHAR_RGBA), linearPremul(), bottomFirst() {}
	void resize(unsigned w, unsigned h) {
		if (w > maxDimension || h > maxDimension) throw std::runtime_error("Image too large: " + std::to_string(w) + "x" + std::to_string(h));
		if (!ptr) textures::resize_pixels(buf, std::size_t{w} * h * 4); else buf.clear();
		width = w;
		height = h;
		ar = float(w) / float(h);
	}
	// The texture loader exchanges the same fields as the original bitmap
	// swap. Linear premultiplication and row order belong to the destination.
	explicit Bitmap(textures::Raster frame):
		buf(std::move(frame.pixels)), ptr(nullptr), width(frame.width), height(frame.height),
		ar(frame.aspect), timestamp(frame.timestamp), fmt(frame.format), linearPremul(false), bottomFirst(false) {}
	textures::Raster release(std::uint64_t ticket) && {
		if (ptr) throw std::logic_error("Cannot transfer a borrowed bitmap.");
		return {ticket, std::move(buf), width, height, ar, timestamp, fmt};
	}
	unsigned char const* data() const { return ptr || buf.empty() ? ptr : buf.data(); }
	unsigned char* data() { return ptr || buf.empty() ? ptr : buf.data(); }
	void copyFromCairo(cairo_surface_t* surface);
	void crop(const unsigned width, const unsigned height, const unsigned x, const unsigned y);
};

using ImageType = images::Kind;
ImageType getImageType(fs::path const& path);
std::string getImageMimeType(fs::path const& path);

// The total number of bytes per line (stride) may be specified. By default no padding at end of line is assumed.
void writePNG(fs::path const& filename, Bitmap const& bitmap, unsigned stride = 0);
void loadPNG(Bitmap& bitmap, fs::path const& filename);
void loadJPEG(Bitmap& bitmap, fs::path const& filename);
void loadWEBP(Bitmap& bitmap, fs::path const& filename);

