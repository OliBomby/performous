#pragma once

#include "texture.hh"
#include "graphic/window.hh"

/// Frame Buffer Object class
class FBO {
  public:
	FBO(const FBO&) = delete;
	const FBO& operator=(const FBO&) = delete;
	/// Generate the FBO and attach a fresh texture to it
	FBO(Window& window, display::Extent size) {
		// Create FBO
		if (glIsFramebuffer(m_fbo) != GL_TRUE) glGenFramebuffers(1, &m_fbo);
		resize(window, size);
	}
	/// Handle clean-up
	~FBO() {
		if (glIsFramebuffer(m_fbo))
			glDeleteFramebuffers(1, &m_fbo);
	}
	/// Returns a reference to the attached texture
	OpenGLTexture<GL_TEXTURE_2D>& getTexture() {
		return m_texture;
	}
	/// Bind the FBO into use
	void bind() {
		glBindFramebuffer(GL_FRAMEBUFFER, m_fbo);
	}
	/// Unbind any FBO
	static void unbind() {
		glBindFramebuffer(GL_FRAMEBUFFER, 0);
	}
	display::Extent extent() const noexcept { return m_size; }
	void resize(Window& window, display::Extent size) {
		m_size = size;
		auto width = static_cast<GLsizei>(size.width);
		auto height = static_cast<GLsizei>(size.height);
		{
			UseTexture tex(window, m_texture);
			glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_FLOAT, nullptr);
			glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
		}
		{
			UseTexture tex(window, m_depth);
			glTexImage2D(GL_TEXTURE_2D, 0, GL_DEPTH_COMPONENT, width, height, 0, GL_DEPTH_COMPONENT, GL_UNSIGNED_INT, nullptr);
			glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
		}
		// Bind texture as COLOR_ATTACHMENT0
		bind();
		glFramebufferTexture2D(GL_DRAW_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, m_texture.id(), 0);
		glFramebufferTexture2D(GL_DRAW_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_TEXTURE_2D, m_depth.id(), 0);
		unbind();
	}
  private:
	display::Extent m_size{};
	GLuint m_fbo {0};
	OpenGLTexture<GL_TEXTURE_2D> m_texture;
	OpenGLTexture<GL_TEXTURE_2D> m_depth;
};
