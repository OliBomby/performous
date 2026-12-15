#include "texture.hh"

#include "assets.hh"
#include "performous-core/src/display.rs.h"
#include "svg.hh"
#include "texturedecode.hh"

#include <stdexcept>

void textures::render_svg(Bytes path, float factor, Raster& frame) {
	loadSVG(frame, assets::path(path), factor);
}

void textures::unsupported_image(Bytes path, Raster&) {
	auto name = assets::path(path);
	if (!fs::is_regular_file(name)) throw std::runtime_error("File not found: " + name.string());
	throw std::runtime_error("Unknown image file format: " + name.string());
}

void updateTextures() {
	if (auto failure = textures::apply_uploads()) failure->rethrow();
}

Texture::Texture(fs::path const& filename) {
	load(textures::placeholder());
	m_load = textures::request(assets::bytes(filename.u8string()),
		std::make_unique<textures::Upload>([this](textures::Raster& frame) { load(frame); }));
}

namespace {
	GLint internalFormat(bool linear) {
		return (!linear && GL_EXT_framebuffer_sRGB ? GL_SRGB_ALPHA : GL_RGBA);
	}
}

void Texture::load(textures::Raster const& bitmap, bool isText, std::uint8_t levels) {
	glutil::GLErrorChecker glerror("Texture::load");
	// Queued images used the destination texture's straight-alpha mode,
	// including cached SVGs. Only direct Cairo text is premultiplied.
	auto transfer = m_storage.upload(bitmap.width, bitmap.height, bitmap.format, isText, levels);
	dimensions = textures::layout(bitmap.aspect).fixed_width(1.0f);

	glActiveTexture(GL_TEXTURE0);
	glBindTexture(type(), id());

	if (transfer.configure) {
		glTexParameteri(type(), GL_TEXTURE_MIN_FILTER, transfer.min_filter);
		glTexParameteri(type(), GL_TEXTURE_MAG_FILTER, transfer.mag_filter);
		if (!isText) glTexParameteri(type(), GL_TEXTURE_MAX_LEVEL, m_storage.levels);
		glerror.check("glTexParameteri");
		if (epoxy_has_gl_extension("GL_EXT_texture_filter_anisotropic")) {
			glTexParameterf(type(), GL_TEXTURE_MAX_ANISOTROPY_EXT, 16.0f);
			glerror.check("MAX_ANISOTROPY_EXT");
		}
	}

	// Load the data into texture
	glPixelStorei(GL_UNPACK_SWAP_BYTES, transfer.swap);
	auto data = bitmap.pixels.empty() ? nullptr : bitmap.pixels.data();
	if (transfer.reuse)
		glTexSubImage2D(type(), 0, 0, 0, bitmap.width, bitmap.height, transfer.channels, transfer.element, data);
	else
		glTexImage2D(type(), 0, internalFormat(isText), bitmap.width, bitmap.height, 0, transfer.channels, transfer.element, data);
	if (m_storage.levels) glGenerateMipmap(type());
}

void Texture::ensureLevels(std::uint8_t levels) {
	if (!m_storage.extend_levels(levels)) return;
	glutil::GLErrorChecker glerror("Texture::ensureLevels");
	glActiveTexture(GL_TEXTURE0);
	glBindTexture(type(), id());
	glTexParameteri(type(), GL_TEXTURE_MAX_LEVEL, m_storage.levels);
	glGenerateMipmap(type());
}

void Texture::drawAt(Window& window, textures::Layout const& area) const {
	if (empty()) return;
	// FIXME: This gets image alpha handling right but our ColorMatrix system always assumes premultiplied alpha
	// (will produce incorrect results for fade effects)
	glBlendFunc(m_storage.premultiplied ? GL_ONE : GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	draw(window, area, tex);
}

void Texture::draw(Window& window, std::array<float, 9> const& matrix) const {
	if (empty()) return;
	// FIXME: This gets image alpha handling right but our ColorMatrix system always assumes premultiplied alpha
	// (will produce incorrect results for fade effects)
	glBlendFunc(m_storage.premultiplied ? GL_ONE : GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	draw(window, dimensions, tex, matrix);
}
