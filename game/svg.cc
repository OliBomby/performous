#include "svg.hh"

#include "assets.hh"
#include "performous-core/src/settings.rs.h"
#include "image.hh"
#include "log.hh"

#include <librsvg/rsvg.h>
#include <cstdint>
#include <iostream>

// Avoid deprecation messages with new versions since Ubuntu 12.10.
#if LIBRSVG_MAJOR_VERSION * 10000 + LIBRSVG_MINOR_VERSION * 100 + LIBRSVG_MICRO_VERSION < 23602
#include <librsvg/rsvg-cairo.h>
#endif

void loadSVG(textures::Raster& bitmap, fs::path const& filename) {
	float factor = settings::svg_lod();
	// Try to load a cached PNG instead
	fs::path cache;
	try {
		auto relative = fs::relative(filename.parent_path(), PathCache::getShareDir());
		auto name = images::svg_cache_path(assets::bytes(PathCache::getCacheDir().u8string()),
			assets::bytes(relative.u8string()), assets::bytes(filename.u8string()), factor);
		cache = assets::path({name.data(), name.size()});
		if (images::cache_current(assets::bytes(filename.u8string()), assets::bytes(cache.u8string()))) {
			loadPNG(bitmap, cache);
			return;
		}
	} catch (std::exception const& error) {
		SpdLogger::debug(LogSystem::IMAGE, "Skipping SVG cache for {}: {}", filename, error.what());
	}
	SpdLogger::debug(LogSystem::IMAGE, "Loading SVG file, path={}.", filename);
	// Open the SVG file in librsvg
#if !GLIB_CHECK_VERSION(2, 36, 0)   // Avoid deprecation warnings
	g_type_init();
#endif
	GError* pError = nullptr;
	std::shared_ptr<RsvgHandle> svgHandle(rsvg_handle_new_from_file(filename.string().c_str(), &pError), g_object_unref);
	if (pError) {
		g_error_free(pError);
		throw std::runtime_error("Unable to load " + filename.string());
	}
#if LIBRSVG_MAJOR_VERSION >= 2 && LIBRSVG_MINOR_VERSION >= 52
	gdouble svg_width = 0.0, svg_height = 0.0;
	gboolean svg_has_viewbox = FALSE;
	gboolean svg_has_size = rsvg_handle_get_intrinsic_size_in_pixels(svgHandle.get(), &svg_width, &svg_height);
	if (svg_has_size == FALSE) {
		SpdLogger::warn(LogSystem::IMAGE, "SVG file, path={} has no defined size, falling back to viewbox.", filename);
		RsvgRectangle svg_rect;
		rsvg_handle_get_intrinsic_dimensions(svgHandle.get(), nullptr, nullptr, nullptr, nullptr, &svg_has_viewbox, &svg_rect);
		if (svg_has_viewbox == FALSE) {
			SpdLogger::error(LogSystem::IMAGE, "SVG file, path={} has no defined size nor a viewbox.", filename);
			throw std::runtime_error(fmt::format("SVG file, path={} can't be rendered.", filename));
		}
		svg_width = svg_rect.width;
		svg_height = svg_rect.height;
	}
	auto size = images::svg_size(svg_width, svg_height, factor, true);
#else //functions are deprecated since 2.46
	// Get SVG dimensions
	RsvgDimensionData svgDimension;
	rsvg_handle_get_dimensions(svgHandle.get(), &svgDimension);
	auto size = images::svg_size(svgDimension.width, svgDimension.height, factor, false);
#endif
	bitmap.resize(size.width, size.height);
	bitmap.format = pix::Format::INT_ARGB;
	// Raster with Cairo
	std::shared_ptr<cairo_surface_t> surface(
	  cairo_image_surface_create_for_data(&bitmap.pixels[0], CAIRO_FORMAT_ARGB32, static_cast<int>(bitmap.width), static_cast<int>(bitmap.height), static_cast<int>(bitmap.width * 4)),
	  cairo_surface_destroy);
	std::shared_ptr<cairo_t> dc(cairo_create(surface.get()), cairo_destroy);
	cairo_scale(dc.get(), factor, factor);
#if LIBRSVG_MAJOR_VERSION >= 2 && LIBRSVG_MINOR_VERSION >= 52
	RsvgRectangle viewport = {0,0, svg_width, svg_height};
	rsvg_handle_render_document(svgHandle.get(),dc.get(), &viewport, NULL);
#else
	rsvg_handle_render_cairo(svgHandle.get(), dc.get());
#endif
	cairo_surface_flush(surface.get());
	images::rgba_from_bgra({bitmap.pixels.data(), bitmap.pixels.size()});
	bitmap.format = pix::Format::CHAR_RGBA;
	// Write to cache so that it can be loaded faster the next time
	if (cache.empty()) return;
	try {
		images::save_svg_cache(assets::bytes(cache.u8string()), size, {bitmap.pixels.data(), bitmap.pixels.size()});
	} catch (std::exception const& error) {
		SpdLogger::warn(LogSystem::IMAGE, "Unable to cache {}: {}", filename, error.what());
	}
}
