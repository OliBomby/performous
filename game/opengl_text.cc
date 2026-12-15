#include "opengl_text.hh"

#include "configuration.hh"
#include "fs.hh"
#include "assets.hh"
#include "graphic/text_renderer.hh"
#include "fontconfig/fontconfig.h"
#include "xmlreader.hh"
#include "performous-core/src/graph.rs.h"
#include "log.hh"
#include "util.hh"

#include <pango/pangocairo.h>

#include <array>
#include <cstdint>
#include <cmath>
#include <string_view>

void loadFonts() {
	auto config = std::unique_ptr<FcConfig, decltype(&FcConfigDestroy)>(FcInitLoadConfig(), &FcConfigDestroy);
	for (fs::path const& font: listFiles("fonts")) {
		FcBool err = FcConfigAppFontAddFile(config.get(), reinterpret_cast<const FcChar8*>(font.string().c_str()));
		SpdLogger::info(LogSystem::TEXT, fmt::runtime("Loading font={} : {})"), font, err == FcTrue ? "OK" : "Error");
	}
	if (!FcConfigBuildFonts(config.get()))
		throw std::runtime_error("Could not build font database.");

		// FcConfigSetCurrent increments the refcount of config, thus the local handle on config can be deleted safely.
	FcConfigSetCurrent(config.get());

	// This would all be very useless if pango+cairo didn't use the fontconfig+freetype backend:

	PangoCairoFontMap *map = PANGO_CAIRO_FONT_MAP(pango_cairo_font_map_get_default());
	SpdLogger::info(LogSystem::TEXT, "PangoCairo using font map={}.", G_OBJECT_TYPE_NAME(map));
	if (pango_cairo_font_map_get_font_type(map) != CAIRO_FONT_TYPE_FT) {
		PangoCairoFontMap *ftMap = PANGO_CAIRO_FONT_MAP(pango_cairo_font_map_new_for_font_type(CAIRO_FONT_TYPE_FT));
		if (ftMap) {
			SpdLogger::info(LogSystem::TEXT, "Switching to font map={}.", G_OBJECT_TYPE_NAME(ftMap));
			pango_cairo_font_map_set_default(ftMap);
		}
		else {
			SpdLogger::error(LogSystem::TEXT, "Can't switch to FreeType; fonts will be unavailable!");
		}
	}
}

namespace {
	notegraph::TextTheme parseTheme(fs::path const& themeFile) {
		try {
			auto style = notegraph::text_theme(readXmlText(themeFile));
			for (auto const& name: style.unknown_colors)
				SpdLogger::warn(LogSystem::IMAGE, "Unknown color: {}; using magenta to highlight.", std::string(name));
			return style;
		} catch (rust::Error const& e) {
			throw std::runtime_error(std::string(e.what()) + " in " + themeFile.string());
		}
	}
}

notegraph::TextTheme TextRenderer::option_style(bool instrument, float& factor) const {
	factor = config["graphic/text_lod"].f();
	return parseTheme(findFile(instrument ? "instrumentmenu_option.svg" : "mainmenu_option.svg"));
}

float drawOption(Window& window, notegraph::MenuLabels& labels, std::string const& name, textures::Layout const& area) {
	return labels.draw_option(TextRenderer{}, window, assets::bytes(name), area, virtH());
}

SvgTxtThemeSimple::SvgTxtThemeSimple(fs::path const& themeFile, float factor):
  m_text(notegraph::text(parseTheme(themeFile), factor)) {}

void SvgTxtThemeSimple::render(std::string const& text) {
	renderBytes(assets::bytes(text));
}

void SvgTxtThemeSimple::renderBytes(rust::Slice<std::uint8_t const> bytes) {
	m_text->prepare(TextRenderer{}, bytes);
}

void SvgTxtThemeSimple::draw(Window& window) {
	m_text->draw_simple(window);
}

SvgTxtTheme::SvgTxtTheme(fs::path const& themeFile, float factor):
  m_text(notegraph::text(parseTheme(themeFile), factor)) {
	dimensions = m_text->area();
}

void SvgTxtTheme::setHighlight(fs::path const& themeFile) {
	m_text->highlight(parseTheme(themeFile));
}

void SvgTxtTheme::draw(Window& window, std::string const& text) {
	drawBytes(window, assets::bytes(text));
}

void SvgTxtTheme::drawBytes(Window& window, rust::Slice<std::uint8_t const> bytes) {
	m_size = m_text->label(TextRenderer{}, window, bytes, dimensions, virtH());
}

void SvgTxtTheme::draw(Window& window, charts::VocalLine const& track, notegraph::Line const& line) {
	m_size = m_text->song_line(TextRenderer{}, window, track, line, dimensions, virtH());
}

notegraph::TextSize SvgTxtTheme::measure(std::string const& text) {
	return m_text->measure(TextRenderer{}, assets::bytes(text));
}
