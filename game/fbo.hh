#pragma once

#include "texture.hh"

/// GL names for one stereo target. Rust supplies the current texture
/// shader on every allocation, including after a shader reload.
class FBO final: public display::Framebuffer {
  public:
	FBO() { glGenFramebuffers(1, &m_fbo); }
	FBO(const FBO&) = delete;
	FBO& operator=(const FBO&) = delete;
	~FBO() override {
		if (glIsFramebuffer(m_fbo)) glDeleteFramebuffers(1, &m_fbo);
	}
	OpenGLTexture& color() override { return m_texture; }
	void bind() const noexcept override { glBindFramebuffer(GL_FRAMEBUFFER, m_fbo); }
	void unbind() const noexcept override { glBindFramebuffer(GL_FRAMEBUFFER, 0); }
	void allocate(display::Attachment part, display::Extent size, std::uint32_t program) override {
		bool depth = part == display::Attachment::Depth;
		GLenum format = depth ? GL_DEPTH_COMPONENT : GL_RGBA;
		UseTexture tex(program, depth ? m_depth : m_texture);
		glTexImage2D(GL_TEXTURE_2D, 0, static_cast<GLint>(format),
		             static_cast<GLsizei>(size.width), static_cast<GLsizei>(size.height),
		             0, format, depth ? GL_UNSIGNED_INT : GL_FLOAT, nullptr);
		glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAX_LEVEL, 0);
	}
	void attach(display::Attachment part) const noexcept override {
		bool depth = part == display::Attachment::Depth;
		glFramebufferTexture2D(GL_DRAW_FRAMEBUFFER, depth ? GL_DEPTH_ATTACHMENT : GL_COLOR_ATTACHMENT0,
		                       GL_TEXTURE_2D, depth ? m_depth.id() : m_texture.id(), 0);
	}

  private:
	GLuint m_fbo{0};
	OpenGLTexture m_texture;
	OpenGLTexture m_depth;
};
