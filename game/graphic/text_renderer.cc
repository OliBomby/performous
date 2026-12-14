#include "text_renderer.hh"
#include "performous-core/src/graph.rs.h"
#include "rust/cxx.h"

#include <pango/pangocairo.h>
#include <cmath>
#include <limits>
#include <memory>
#include <string_view>

namespace {
	static_assert(PANGO_SCALE == 1024 && PANGO_WEIGHT_NORMAL == 400 && PANGO_WEIGHT_BOLD == 700 && PANGO_WEIGHT_ULTRABOLD == 800);
	static_assert(PANGO_ALIGN_LEFT == 0 && PANGO_ALIGN_CENTER == 1 && PANGO_ALIGN_RIGHT == 2);
	static_assert(PANGO_STYLE_NORMAL == 0 && PANGO_STYLE_OBLIQUE == 1 && PANGO_STYLE_ITALIC == 2);

	struct Layout {
		notegraph::Font font;
		std::unique_ptr<PangoLayout, decltype(&g_object_unref)> layout{nullptr, g_object_unref};

		Layout(TextStyle const& style, float factor):
			font(notegraph::font(style.fontalign, style.fontweight, style.fontstyle, style.fontsize, style.stroke_width, factor))
		{
			std::unique_ptr<PangoFontDescription, decltype(&pango_font_description_free)>
				desc(pango_font_description_new(), pango_font_description_free);
			pango_font_description_set_weight(desc.get(), static_cast<PangoWeight>(font.weight));
			pango_font_description_set_style(desc.get(), static_cast<PangoStyle>(font.style));
			pango_font_description_set_family(desc.get(), style.fontfamily.c_str());
			pango_font_description_set_absolute_size(desc.get(), font.absolute_size);
			std::unique_ptr<PangoContext, decltype(&g_object_unref)>
				context(pango_font_map_create_context(pango_cairo_font_map_get_default()), g_object_unref);
			layout.reset(pango_layout_new(context.get()));
			pango_layout_set_alignment(layout.get(), static_cast<PangoAlignment>(font.alignment));
			pango_layout_set_font_description(layout.get(), desc.get());
		}

		Size extents(std::string_view text) {
			if (text.size() > static_cast<std::size_t>(std::numeric_limits<int>::max()))
				throw std::length_error("Text exceeds the Pango layout limit");
			pango_layout_set_text(layout.get(), text.data(), static_cast<int>(text.size()));
			PangoRectangle rect;
			pango_layout_get_pixel_extents(layout.get(), nullptr, &rect);
			return {static_cast<float>(rect.width) + font.border, static_cast<float>(rect.height) + font.border};
		}

		void tabs(std::string const& text, TextStyle const& style) {
			if (text.find('\t') == std::string::npos) return;
			// Column measurement historically applies the quality multiplier twice.
			// Use a single measurement layout for all the cells and the spacer.
			Layout measurement(style, font.scale);
			auto cells = notegraph::cells({reinterpret_cast<std::uint8_t const*>(text.data()), text.size()});
			for (auto& cell: cells) {
				auto part = std::string_view(text).substr(cell.start, cell.len);
				cell.width = measurement.extents(part).width / measurement.font.scale;
			}
			auto spacer = measurement.extents("WWWW").width / measurement.font.scale;
			auto stops = notegraph::tab_stops({cells.data(), cells.size()}, font.scale, spacer);
			std::unique_ptr<PangoTabArray, decltype(&pango_tab_array_free)>
				tabs(pango_tab_array_new(static_cast<int>(stops.count), TRUE), pango_tab_array_free);
			for (std::size_t i = 0; i < stops.count; ++i)
				pango_tab_array_set_tab(tabs.get(), static_cast<int>(i), PANGO_TAB_LEFT, stops.positions[i]);
			pango_layout_set_tabs(layout.get(), tabs.get());
		}
	};
}

OpenGLText TextRenderer::render(std::string const& text, TextStyle const& style, float m) {
	Layout shaped(style, m);
	shaped.tabs(text, style);
	auto& layout = shaped.layout;
	auto const border = shaped.font.border;
	auto const [width, height] = shaped.extents(text);
	if (!std::isfinite(width) || !std::isfinite(height) || width < 0 || height < 0 ||
		width >= Bitmap::maxDimension + 1 || height >= Bitmap::maxDimension + 1)
		throw std::runtime_error("Invalid text bitmap dimensions");

	// Create Cairo surface and drawing context
	std::unique_ptr<cairo_surface_t, decltype(&cairo_surface_destroy)> surface(
	  cairo_image_surface_create(CAIRO_FORMAT_ARGB32, static_cast<int>(width), static_cast<int>(height)),
	  cairo_surface_destroy);
	if (cairo_surface_status(surface.get()) != CAIRO_STATUS_SUCCESS)
		throw std::runtime_error(cairo_status_to_string(cairo_surface_status(surface.get())));
	std::unique_ptr<cairo_t, decltype(&cairo_destroy)> dc(cairo_create(surface.get()), cairo_destroy);
	// Keep things sharp and fast, we scale with OpenGL anyway...
	cairo_set_antialias(dc.get(), CAIRO_ANTIALIAS_FAST);
	cairo_push_group_with_content (dc.get(), CAIRO_CONTENT_COLOR_ALPHA);
	cairo_set_operator(dc.get(),CAIRO_OPERATOR_SOURCE);
	// Add Pango line and path to proper position on the DC
	cairo_move_to(dc.get(), 0.5f * border, 0.5f * border);  // Margins needed for border stroke to fit in
	pango_cairo_update_layout(dc.get(), layout.get());
	pango_cairo_layout_path(dc.get(), layout.get());
	// Render text
	if (style.fill_col.a > 0.0f) {
		cairo_set_source_rgba(dc.get(), style.fill_col.r, style.fill_col.g, style.fill_col.b, style.fill_col.a);
		cairo_fill_preserve(dc.get());
	}
	// Render text border
	if (style.stroke_col.a > 0.0f) {
		// Use proper line-joins and caps.
		cairo_set_line_join (dc.get(), style.LineJoin());
		cairo_set_line_cap (dc.get(), style.LineCap());
		cairo_set_miter_limit(dc.get(), style.stroke_miterlimit);
		cairo_set_line_width(dc.get(), border);
		cairo_set_source_rgba(dc.get(), style.stroke_col.r, style.stroke_col.g, style.stroke_col.b, style.stroke_col.a);
		cairo_stroke(dc.get());
	}
	cairo_pop_group_to_source(dc.get());
	cairo_set_operator(dc.get(),CAIRO_OPERATOR_OVER);
	cairo_paint(dc.get());
	if (cairo_status(dc.get()) != CAIRO_STATUS_SUCCESS)
		throw std::runtime_error(cairo_status_to_string(cairo_status(dc.get())));
	cairo_surface_flush(surface.get());
	// Load into m_texture (OpenGL texture)
	Bitmap bitmap(cairo_image_surface_get_data(surface.get()));
	bitmap.fmt = pix::Format::INT_ARGB;
	bitmap.linearPremul = true;
	auto bitmapWidth = static_cast<unsigned>(cairo_image_surface_get_width(surface.get()));
	auto bitmapHeight = static_cast<unsigned>(cairo_image_surface_get_height(surface.get()));
	bitmap.resize(bitmapWidth, bitmapHeight);
	auto texture = std::make_unique<Texture>();
	texture->load(bitmap, true);

	// We don't want text quality multiplier m to affect rendering size...
	return OpenGLText(text, texture, width / shaped.font.scale, height / shaped.font.scale);
}

Size TextRenderer::measure(std::string const& text, TextStyle const& style, float m) {
	Layout measurement(style, m);
	auto size = measurement.extents(text);
	return {size.width / measurement.font.scale, size.height / measurement.font.scale};
}
