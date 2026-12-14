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

/// Fluent adapter for screen code that still constructs rectangles in C++.
class Dimensions {
	using Anchor = textures::Anchor;
	using Sizing = textures::Sizing;
	textures::Layout m_layout{};
	Dimensions& size(Sizing mode, float w, float h) {
		m_layout.resize(mode, w, h);
		return *this;
	}

public:
	Dimensions(float aspect = 0.0f) { m_layout.aspect = aspect; }
	Dimensions(float x, float y, float w, float h):
		m_layout{0.0f, x, y, w, h, Anchor::Start, Anchor::Start, Anchor::Center} {}

	Dimensions& middle(float x = 0.0f) { m_layout.x = x; m_layout.horizontal = Anchor::Center; return *this; }
	Dimensions& left(float x = 0.0f) { m_layout.x = x; m_layout.horizontal = Anchor::Start; return *this; }
	Dimensions& right(float x = 0.0f) { m_layout.x = x; m_layout.horizontal = Anchor::End; return *this; }
	Dimensions& center(float y = 0.0f) { m_layout.y = y; m_layout.vertical = Anchor::Center; return *this; }
	Dimensions& top(float y = 0.0f) { m_layout.y = y; m_layout.vertical = Anchor::Start; return *this; }
	Dimensions& bottom(float y = 0.0f) { m_layout.y = y; m_layout.vertical = Anchor::End; return *this; }
	Dimensions& screenCenter(float y = 0.0f) { m_layout.screen = Anchor::Center; return center(y); }
	Dimensions& screenTop(float y = 0.0f) { m_layout.screen = Anchor::Start; return top(y); }
	Dimensions& screenBottom(float y = 0.0f) { m_layout.screen = Anchor::End; return bottom(y); }
	Dimensions& move(float x, float y) { m_layout.x += x; m_layout.y += y; return *this; }
	Dimensions& ar(float aspect) { m_layout.aspect = aspect; return fixedWidth(w()); }
	Dimensions& fixedWidth(float width) { return size(Sizing::Width, width, 0.0f); }
	Dimensions& fixedHeight(float height) { return size(Sizing::Height, 0.0f, height); }
	Dimensions& fitInside(float w, float h) { return size(Sizing::Inside, w, h); }
	Dimensions& fitOutside(float w, float h) { return size(Sizing::Outside, w, h); }
	Dimensions& stretch(float w, float h) { return size(Sizing::Stretch, w, h); }
	float ar() const { return m_layout.aspect; }
	float x1() const { return m_layout.left(); }
	float y1() const { return m_layout.top(virtH()); }
	float x2() const { return x1() + w(); }
	float y2() const { return y1() + h(); }
	float xc() const { return x1() + 0.5f * w(); }
	float yc() const { return y1() + 0.5f * h(); }
	float w() const { return m_layout.width; }
	float h() const { return m_layout.height; }
	textures::Layout const& layout() const { return m_layout; }
};

/// texture coordinates
struct TexCoords {
	float x1; ///< left
	float y1; ///< top
	float x2; ///< right
	float y2; ///< bottom
	/// constructor
	TexCoords(float x1_ = 0.0f, float y1_ = 0.0f, float x2_ = 1.0f, float y2_ = 1.0f):
	  x1(x1_), y1(y1_), x2(x2_), y2(y2_) {}
	textures::Uv uv() const { return {x1, y1, x2, y2}; }
};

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
	void draw(Window&, Dimensions const& dim, TexCoords const& tex = TexCoords()) const;
	void draw(Window&, Dimensions const& dim, TexCoords const& tex, std::array<float, 9> const& matrix) const;
	/// draw a subsection of the orig dimensions, cropping by tex
	void drawCropped(Window&, Dimensions const& orig, TexCoords const& tex) const;
  private:
	void drawQuad(Window& window, textures::Quad const& quad) const;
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

template <GLenum Type> void OpenGLTexture<Type>::draw(Window& window, Dimensions const& dim, TexCoords const& tex) const {
	drawQuad(window, dim.layout().quad(virtH(), tex.uv(), false, {}));
}

template <GLenum Type> void OpenGLTexture<Type>::draw(Window& window, Dimensions const& dim, TexCoords const& tex, std::array<float, 9> const& matrix) const {
	drawQuad(window, dim.layout().quad(virtH(), tex.uv(), false, {matrix.data(), matrix.size()}));
}

template <GLenum Type> void OpenGLTexture<Type>::drawCropped(Window& window, Dimensions const& orig, TexCoords const& tex) const {
	drawQuad(window, orig.layout().quad(virtH(), tex.uv(), true, {}));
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
	Dimensions dimensions;
	/// texture coordinates
	TexCoords tex;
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

