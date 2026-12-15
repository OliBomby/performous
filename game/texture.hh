#pragma once

#include "graphic/glutil.hh"
#include "image.hh"
#include "graphic/window.hh"

#include <array>
#include <cairo.h>

#include <algorithm>
#include <cstdint>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

inline constexpr textures::Uv fullTexture{0.0f, 0.0f, 1.0f, 1.0f};

Shader& getShader(Window&, std::string const& name);

/** @short A RAII wrapper for allocating/deallocating OpenGL texture ID **/
template <GLenum Type> class OpenGLTexture {
  public:
	OpenGLTexture(const OpenGLTexture&) = delete;
	const OpenGLTexture& operator=(const OpenGLTexture&) = delete;
	/// return Type
	static GLenum type() { return Type; };
	static Shader& shader(Window& window) { return getShader(window, "texture"); }
	OpenGLTexture(): m_id() { glGenTextures(1, &m_id); }
	~OpenGLTexture() { glDeleteTextures(1, &m_id); }
	/// returns id
	GLuint id() const { return m_id; };
	/// draw in given dimensions, with given texture coordinates
	void draw(Window&, textures::Layout const& dim, textures::Uv const& tex = fullTexture) const;
	void draw(Window&, textures::Layout const& dim, textures::Uv const& tex, std::array<float, 9> const& matrix) const;
	/// draw a subsection of the orig dimensions, cropping by tex
	void drawCropped(Window&, textures::Layout const& orig, textures::Uv const& tex) const;
	void drawQuad(Window& window, textures::Quad const& quad) const;
  private:
	GLuint m_id;
	mutable GLint m_wrap = 0;
};

/** @short A RAII wrapper for binding to a texture (using it, modifying it) **/
class UseTexture {
  public:
	UseTexture(const UseTexture&) = delete;
	const UseTexture& operator=(const UseTexture&) = delete;
	/// constructor
	template <GLenum Type> UseTexture(Window& window, OpenGLTexture<Type> const& tex):
	  m_shader(
		  /* hack of the year */
		  (glutil::GLErrorChecker("UseTexture"), glActiveTexture(GL_TEXTURE0),
		  glBindTexture(Type, tex.id()), tex.shader(window))) {
	  }

  private:
	UseShader m_shader;
};

template <GLenum Type> void OpenGLTexture<Type>::drawQuad(Window& window, textures::Quad const& quad) const {
	glutil::GLErrorChecker glerror("OpenGLTexture::draw()");
	UseTexture texture(window, *this);
	glerror.check("texture");
	// Wrapping belongs to this texture ID, independent of the bound unit.
	GLint wrap = quad.repeating ? GL_REPEAT : GL_CLAMP_TO_EDGE;
	if (m_wrap != wrap) {
		glTexParameteri(type(), GL_TEXTURE_WRAP_S, wrap);
		glTexParameteri(type(), GL_TEXTURE_WRAP_T, wrap);
		glerror.check("repeat mode");
		m_wrap = wrap;
	}
	glutil::drawVertices(GL_TRIANGLE_STRIP, quad.vertices.data(), 4);
}

template <GLenum Type> void OpenGLTexture<Type>::draw(Window& window, textures::Layout const& dim, textures::Uv const& tex) const {
	drawQuad(window, dim.quad(virtH(), tex, false, {}));
}

template <GLenum Type> void OpenGLTexture<Type>::draw(Window& window, textures::Layout const& dim, textures::Uv const& tex, std::array<float, 9> const& matrix) const {
	drawQuad(window, dim.quad(virtH(), tex, false, {matrix.data(), matrix.size()}));
}

template <GLenum Type> void OpenGLTexture<Type>::drawCropped(Window& window, textures::Layout const& orig, textures::Uv const& tex) const {
	drawQuad(window, orig.quad(virtH(), tex, true, {}));
}

void updateTextures();

/// A RAII wrapper for texture loading worker thread. There must be exactly one (global) instance whenever any Textures exist.
/// It must outlive every Texture created from a file: a Texture destroyed after it would dereference a null loader.
class TextureLoader {
public:
	using Ticket = std::uint64_t;  ///< Identifies one load request; never reused, 0 means none
	TextureLoader();
	~TextureLoader();
	static std::optional<rust::Box<textures::Prefetch>> prefetch(rust::Str file);
};

/**
* @short High level texture/image wrapper on top of OpenGLTexture
**/
class Texture: public OpenGLTexture<GL_TEXTURE_2D> {
public:
	struct Impl;
	/// dimensions
	textures::Layout dimensions{};
	/// texture coordinates
	textures::Uv tex = fullTexture;
	Texture() = default;
	/// creates texture from file
	Texture(fs::path const& filename);
	~Texture();
	bool empty() const { return m_storage.width == 0 || m_storage.height == 0; } ///< Test if the loading has failed
	/// draws texture
	void draw(Window&) const;
	void draw(Window&, std::array<float, 9> const&) const;
	using OpenGLTexture<GL_TEXTURE_2D>::draw;
	/// loads texture into buffer
	void load(textures::Raster const& bitmap, bool isText = false, std::uint8_t levels = 4);
	void ensureLevels(std::uint8_t levels);
	float width() const { return static_cast<float>(m_storage.width); }
	float height() const { return static_cast<float>(m_storage.height); }
private:
	textures::Storage m_storage{};
	TextureLoader::Ticket m_loadTicket = 0;  ///< The TextureLoader job loading this texture's file (0 if none)
};

