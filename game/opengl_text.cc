#include "opengl_text.hh"

#include "configuration.hh"
#include "i18n.hh"
#include "unicode.hh"
#include "fs.hh"
#include "assets.hh"
#include "graphic/text_renderer.hh"
#include "fontconfig/fontconfig.h"
#include "xmlreader.hh"
#include "performous-core/src/graph.rs.h"
#include "performous-core/src/dance.rs.h"
#include "log.hh"
#include "util.hh"

#include <pango/pangocairo.h>

#include <array>
#include <cstdint>
#include <cmath>
#include <cstdlib>
#include <limits>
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

rust::Vec<std::uint8_t> TextRenderer::theme_path(rust::Str name) const {
	auto file = findFile(std::string(name)).u8string();
	rust::Vec<std::uint8_t> path;
	path.reserve(file.size());
	for (auto c: file) path.push_back(static_cast<std::uint8_t>(c));
	return path;
}

std::shared_ptr<Texture> TextRenderer::image(rust::Str name) const {
	if (name.empty()) return std::make_shared<Texture>();
	return std::make_shared<Texture>(findFile(std::string(name)));
}

textures::Layout TextRenderer::area(Texture const& image) const noexcept { return image.dimensions; }
std::shared_ptr<Texture> TextRenderer::open_image(rust::Slice<std::uint8_t const> file) const {
	return std::make_shared<Texture>(assets::path(file));
}
void TextRenderer::upload_image(std::shared_ptr<Texture> const& image, textures::Raster const& frame, std::uint8_t levels) const {
	image->load(frame, false, levels);
}
void TextRenderer::ensure_levels(std::shared_ptr<Texture> const& image, std::uint8_t levels) const {
	image->ensureLevels(levels);
}
float TextRenderer::screen_width() const noexcept { return screenW(); }
settings::Registry const& TextRenderer::settings() const noexcept { return *config.live; }
float TextRenderer::pixel_width(Texture const& image) const noexcept { return image.width(); }
bool TextRenderer::empty_image(Texture const& image) const noexcept { return image.empty(); }
void TextRenderer::set_area(std::shared_ptr<Texture> const& image, textures::Layout const& area) const {
	if (!image) throw std::logic_error("Missing image");
	image->dimensions = area;
}
void TextRenderer::place_image(Window& window, std::shared_ptr<Texture> const& image, textures::Layout const& area) const {
	set_area(image, area);
	image->draw(window);
}
namespace {
	void drawTriangles(rust::Slice<textures::Vertex const> vertices) {
		if (vertices.size() > std::numeric_limits<GLsizei>::max()) throw std::out_of_range("Triangle count outside vertex buffer");
		glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}
}
void TextRenderer::fill_background(Window& window, textures::Quad const& quad) const {
	bindShader(window.programs().texture);
	glutil::drawVertices(GL_TRIANGLE_STRIP, quad.vertices.data(), 4);
}
void TextRenderer::solid_triangles(Window& window, rust::Slice<textures::Vertex const> vertices) const {
	UseShader shader(window.programs().color);
	drawTriangles(vertices);
}
void TextRenderer::triangles(Window& window, Texture const& texture, rust::Slice<textures::Vertex const> vertices) const {
	UseTexture bind(window, texture);
	drawTriangles(vertices);
}
void TextRenderer::image_at(Window& window, Texture const& image, textures::Layout const& area) const {
	image.drawAt(window, area);
}
void TextRenderer::paint_quad(Window& window, Texture const& image, textures::Quad const& quad) const {
	image.drawQuad(window, quad);
}

void TextRenderer::strips(Window& window, Texture const& image, rust::Slice<textures::Vertex const> vertices,
		rust::Slice<notegraph::Strip const> strips) const {
	UseTexture bind(window, image);
	for (auto const& strip: strips) {
		if (strip.first > vertices.size() || strip.count > vertices.size() - strip.first ||
				strip.count > std::numeric_limits<GLsizei>::max())
			throw std::out_of_range("Triangle strip outside vertex buffer");
		glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data() + strip.first, static_cast<GLsizei>(strip.count));
	}
}
void TextRenderer::sprites(Window& window, Texture const& texture, rust::Slice<dance::Sprite const> sprites,
		rust::Slice<textures::Vertex const> tail) const {
	UseShader shader(window.programs().dance);
	for (auto const& sprite: sprites) {
		glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().dance, sizeof(sprite.block), &sprite.block);
		glActiveTexture(GL_TEXTURE0);
		glBindTexture(texture.type(), texture.id());
		glutil::drawVertices(GL_TRIANGLE_STRIP, sprite.icon.vertices.data(), 4);
	}
	if (!tail.empty()) glutil::drawVertices(GL_TRIANGLE_STRIP, tail.data(), static_cast<GLsizei>(tail.size()));
}

float TextRenderer::random_phase() const noexcept { return static_cast<float>(std::rand() / double(RAND_MAX)); }

display::Transforms& TextRenderer::layers(Window& window) const noexcept { return window.m_transforms; }
void TextRenderer::sync_layers(Window& window, bool colorOnly) const noexcept {
	if (colorOnly) window.updateColor();
	else window.updateTransforms();
}
rust::String TextRenderer::title_case(rust::Str key) const { return UnicodeUtil::toTitle(std::string(key)); }
rust::String TextRenderer::translate(rust::Str key) const { return _(std::string(key)); }

notegraph::TextTheme TextRenderer::style(rust::Str name) const {
	return parseTheme(findFile(std::string(name)));
}

float TextRenderer::text_lod() const { return config["graphic/text_lod"].f(); }
float TextRenderer::screen_height() const noexcept { return virtH(); }
