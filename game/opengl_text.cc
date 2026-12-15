#include "opengl_text.hh"


#include "fs.hh"
#include "graphic/text_renderer.hh"
#include "graphic/lyrics_color_trans.hh"
#include "graphic/video_driver.hh"
#include "fontconfig/fontconfig.h"
#include "xmlreader.hh"
#include "performous-core/src/graph.rs.h"
#include "log.hh"
#include "util.hh"

#include <pango/pangocairo.h>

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

OpenGLText::OpenGLText(std::unique_ptr<Texture> texture, float width, float height)
: m_texture(std::move(texture)), m_width(width), m_height(height) {}

void OpenGLText::draw(Window& window) {
	m_texture->draw(window);
}

void OpenGLText::draw(Window& window, Dimensions &_dim, TexCoords &_tex) {
	m_texture->dimensions = _dim;
	m_texture->tex = _tex;
	m_texture->draw(window);
}

namespace {
	void parseTheme(fs::path const& themeFile, TextStyle &_theme, float &_width, float &_height, float &_x, float &_y, SvgTxtTheme::Align& _align) {
		try {
			auto style = notegraph::text_theme(readXmlText(themeFile));
			_width = style.width;
			_height = style.height;
			_x = style.x;
			_y = style.y;
			_theme.fontsize = style.font_size;
			_theme.fontfamily = std::string(style.font_family);
			_theme.fontstyle = std::string(style.font_style);
			_theme.fontweight = std::string(style.font_weight);
			_theme.fontalign = std::string(style.anchor);
			_theme.stroke_width = style.stroke_width;
			_theme.stroke_miterlimit = style.miter_limit;
			_theme.stroke_linejoin = std::string(style.join);
			_theme.stroke_linecap = std::string(style.cap);
			auto rgba = [](auto const& c) { return Color(c[0], c[1], c[2], c[3]); };
			_theme.fill_col = rgba(style.fill);
			_theme.stroke_col = rgba(style.stroke);
			for (auto const& name: style.unknown_colors)
				SpdLogger::warn(LogSystem::IMAGE, "Unknown color: {}; using magenta to highlight.", std::string(name));
			if (_theme.fontalign == "start") _align = SvgTxtTheme::Align::LEFT;
			else if (_theme.fontalign == "middle") _align = SvgTxtTheme::Align::CENTER;
			else if (_theme.fontalign == "end") _align = SvgTxtTheme::Align::RIGHT;
		} catch (rust::Error const& e) {
			throw std::runtime_error(std::string(e.what()) + " in " + themeFile.string());
		}
	}
}

SvgTxtThemeSimple::SvgTxtThemeSimple(fs::path const& themeFile, float factor) : m_factor(factor) {
	SvgTxtTheme::Align a;
	float tmp;
	parseTheme(themeFile, m_text, tmp, tmp, tmp, tmp, a);
}

void SvgTxtThemeSimple::render(std::string const& text) {
	if (!m_opengl_text.get() || m_cache_text != text) {
		m_cache_text = text;

		static TextRenderer renderer;

		m_opengl_text = std::make_unique<OpenGLText>(renderer.render(text, m_text, m_factor));
	}
}

void SvgTxtThemeSimple::draw(Window& window) {
	m_opengl_text->draw(window);
}

SvgTxtTheme::SvgTxtTheme(fs::path const& themeFile, float factor): m_align(), m_factor(factor), m_texture_width(0.0f), m_texture_height(0.0f) {
	parseTheme(themeFile, m_textstyle, m_width, m_height, m_x, m_y, m_align);
	dimensions.stretch(0.0f, 0.0f).middle(-0.5f + m_x / m_width).center((m_y - 0.5f * m_height) / m_width);
}

void SvgTxtTheme::setHighlight(fs::path const& themeFile) {
	float a,b,c,d;
	Align e;
	parseTheme(themeFile, m_textstyle_highlight, a, b, c, d, e);
}

void SvgTxtTheme::draw(Window& window, std::string const& text) {
	drawRun(window, m_run.update_label({reinterpret_cast<std::uint8_t const*>(text.data()), text.size()}));
}

void SvgTxtTheme::draw(Window& window, charts::VocalLine const& track, notegraph::Line const& line) {
	drawRun(window, m_run.update_lyrics(track, line));
}

void SvgTxtTheme::drawRun(Window& window, bool changed) {
	// Retry a partial upload if an earlier render failed.
	if (changed || m_opengl_text.size() != m_run.glyphs.size()) {
		m_opengl_text.clear();
		m_opengl_text.reserve(m_run.glyphs.size());
		TextRenderer renderer;
		std::string_view text(m_run.bytes.empty() ? "" : reinterpret_cast<char const*>(m_run.bytes.data()), m_run.bytes.size());
		std::size_t start = 0;
		for (auto& glyph: m_run.glyphs) {
			auto& texture = m_opengl_text.emplace_back(renderer.render(text.substr(start, glyph.end - start), m_textstyle, m_factor));
			glyph.width = texture.getWidth();
			glyph.height = texture.getHeight();
			start = glyph.end;
		}
	}
	auto size = m_run.place_text(dimensions.x1(), static_cast<std::uint8_t>(m_align), Constant::targetWidth);
	m_texture_width = size.width;
	m_texture_height = size.height;
	for (std::size_t i = 0; i < m_run.parts.size(); ++i) {
		auto const& part = m_run.parts[i];
		if (part.width == 0.0f || part.height == 0.0f) continue;
		Dimensions dim;
		dim.stretch(part.width, part.height).middle(part.center).center(dimensions.y1());
		TexCoords tex;
		if (part.factor > 1.0f) {
			LyricColorTrans lc(window, m_textstyle.fill_col, m_textstyle.stroke_col, m_textstyle_highlight.fill_col, m_textstyle_highlight.stroke_col);
			m_opengl_text[i].draw(window, dim, tex);
		} else {
			m_opengl_text[i].draw(window, dim, tex);
		}
	}
}

Size SvgTxtTheme::measure(std::string const& text) {
	auto width = 0.0f;

	for (auto&& t : m_opengl_text)
		width += t.getWidth();
	return TextRenderer().measure(text, m_textstyle, m_factor) / width;
}

