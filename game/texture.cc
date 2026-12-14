#include "texture.hh"

#include "configuration.hh"
#include "game.hh"
#include "graphic/video_driver.hh"
#include "log.hh"
#include "screen.hh"
#include "svg.hh"
#include "texturejobqueue.hh"
#include "texturedecode.hh"
#include "util.hh"

#include <cctype>
#include <stdexcept>
#include <sstream>
#include <type_traits>
#include <vector>

Shader& getShader(Window& window, std::string const& name) {
	return window.shader(name);  // FIXME
}

void textures::decode_texture(rust::Slice<std::uint8_t const> path, textures::Raster& frame) {
	auto name = assets::path(path);
	Bitmap bitmap;
	try {
		if (!fs::is_regular_file(name))
		{
			throw std::runtime_error("File not found: " + name.string());
		}
		else
		{
			const ImageType image_type{getImageType(name)};
			if (image_type == ImageType::SVG)
				loadSVG(bitmap, name);
			else if (image_type == ImageType::JPEG)
				loadJPEG(bitmap, name);
			else if (image_type == ImageType::PNG)
				loadPNG(bitmap, name);
			else if (image_type == ImageType::WEBP)
				loadWEBP(bitmap, name);
			else
				throw std::runtime_error("Unknown image file format: " + name.string());
		}
	}
	catch (std::exception& e) {
		SpdLogger::error(LogSystem::IMAGE, "Error loading texture, exception={}", e.what());
		return;
	}
	frame = std::move(bitmap).release(0);
}

namespace {
/// The one loader, created and destroyed by TextureLoader. Only used in this file.
std::unique_ptr<TextureJobQueue> gTextureLoader = nullptr;
}  // namespace

static_assert(std::is_same_v<TextureLoader::Ticket, TextureJobQueue::Ticket>, "texture.hh declares Ticket separately to avoid including texturejobqueue.hh");

TextureLoader::TextureLoader() {
	if (gTextureLoader) throw std::logic_error("Texture Loader initialized twice. There can be only one.");
	gTextureLoader = std::make_unique<TextureJobQueue>();
}

TextureLoader::~TextureLoader() { gTextureLoader.reset(); }

void updateTextures() { gTextureLoader->apply(); }

template <typename T> TextureLoader::Ticket loader(T* target, fs::path const& name) {
	// Temporarily add 1x1 pixel black texture
	Bitmap bitmap;
	bitmap.fmt = pix::Format::RGB;
	bitmap.resize(1, 1);
	target->load(bitmap);
	// Ask the loader to retrieve the image. The callback only runs on the main thread, and ~Texture()
	// removes the job first, so it never runs for a destroyed Texture.
	return gTextureLoader->push(name, [target](Bitmap& bitmap){ target->load(bitmap); });
}

Texture::Texture(fs::path const& filename) { m_loadTicket = loader(this, filename); }
Texture::~Texture() { if (m_loadTicket) gTextureLoader->remove(m_loadTicket); }

namespace {
	GLint internalFormat(bool linear) {
		return (!linear && GL_EXT_framebuffer_sRGB ? GL_SRGB_ALPHA : GL_RGBA);
	}
}

void Texture::load(Bitmap const& bitmap, bool isText, std::uint8_t levels) {
	glutil::GLErrorChecker glerror("Texture::load");
	auto transfer = m_storage.upload(bitmap.width, bitmap.height, bitmap.fmt, bitmap.linearPremul, isText ? 0 : levels);
	dimensions = Dimensions(bitmap.ar).fixedWidth(1.0f);

	glActiveTexture(GL_TEXTURE0);
	glBindTexture(type(), id());

	// When texture area is small, bilinear filter the closest mipmap
	glTexParameterf(type(), GL_TEXTURE_MIN_FILTER, isText ? GL_LINEAR : GL_LINEAR_MIPMAP_NEAREST);
	// When texture area is large, bilinear filter the original
	glTexParameterf(type(), GL_TEXTURE_MAG_FILTER, isText ? GL_NEAREST : GL_LINEAR);
	if (!isText) glTexParameteri(type(), GL_TEXTURE_MAX_LEVEL, m_storage.levels);
	glerror.check("glTexParameterf");

	// Anisotropy is potential trouble maker
	if (epoxy_has_gl_extension("GL_EXT_texture_filter_anisotropic")) {
		glTexParameterf(GL_TEXTURE_2D, GL_TEXTURE_MAX_ANISOTROPY_EXT, 16.0f);
		glerror.check("MAX_ANISOTROPY_EXT");
	}

	// Load the data into texture
	glPixelStorei(GL_UNPACK_SWAP_BYTES, transfer.swap);
	if (transfer.reuse)
		glTexSubImage2D(type(), 0, 0, 0, bitmap.width, bitmap.height, transfer.channels, transfer.element, bitmap.data());
	else
		glTexImage2D(type(), 0, internalFormat(bitmap.linearPremul), bitmap.width, bitmap.height, 0, transfer.channels, transfer.element, bitmap.data());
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

void Texture::draw(Window& window) const {
	if (empty()) return;
	// FIXME: This gets image alpha handling right but our ColorMatrix system always assumes premultiplied alpha
	// (will produce incorrect results for fade effects)
	glBlendFunc(m_storage.premultiplied ? GL_ONE : GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	draw(window, dimensions, TexCoords(tex.x1, tex.y1, tex.x2, tex.y2));
}

void Texture::draw(Window& window, std::array<float, 9> const& matrix) const {
	if (empty()) return;
	// FIXME: This gets image alpha handling right but our ColorMatrix system always assumes premultiplied alpha
	// (will produce incorrect results for fade effects)
	glBlendFunc(m_storage.premultiplied ? GL_ONE : GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	draw(window, dimensions, TexCoords(tex.x1, tex.y1, tex.x2, tex.y2), matrix);
}
