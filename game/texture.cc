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

void textures::decode_texture(rust::Slice<std::uint8_t const> path, textures::Raster& bitmap) {
	auto name = assets::path(path);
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
		bitmap = {};
		bitmap.format = pix::Format::CHAR_RGBA;
	}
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

std::optional<rust::Box<textures::Prefetch>> TextureLoader::prefetch(rust::Str file) {
	if (file.empty()) return {};
	// Only fail for missing artwork when a player actually selects it.
	try {
		auto result = assets::installation().lookup(config["game/theme"].getEnumName(), assets::bytes(std::string(file)));
		if (!result.found.bytes.empty()) return gTextureLoader->prefetch({result.found.bytes.data(), result.found.bytes.size()});
	} catch (rust::Error const& e) {
		SpdLogger::debug(LogSystem::IMAGE, "Texture prefetch skipped: {}", e.what());
	}
	return {};
}

void updateTextures() { gTextureLoader->apply(); }

template <typename T> TextureLoader::Ticket loader(T* target, fs::path const& name) {
	// Temporarily add 1x1 pixel black texture
	textures::Raster bitmap{};
	bitmap.format = pix::Format::RGB;
	bitmap.resize(1, 1);
	target->load(bitmap);
	// Ask the loader to retrieve the image. The callback only runs on the main thread, and ~Texture()
	// removes the job first, so it never runs for a destroyed Texture.
	return gTextureLoader->push(name, [target](textures::Raster& bitmap){ target->load(bitmap); });
}

Texture::Texture(fs::path const& filename) { m_loadTicket = loader(this, filename); }
Texture::~Texture() { if (m_loadTicket) gTextureLoader->remove(m_loadTicket); }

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
	dimensions = Dimensions(bitmap.aspect).fixedWidth(1.0f);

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
