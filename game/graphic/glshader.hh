#pragma once

#include "glutil.hh"
#include "performous-core/src/shader.rs.h"
#include <memory>

std::unique_ptr<shaders::Driver> shaderDriver();

inline void bindShader(GLuint program) {
	glutil::GLErrorChecker ec("Shader::bind");
	glUseProgram(program);
}

/// Restore the previous program after drawing a textured or colored object.
struct UseShader {
	explicit UseShader(GLuint program) {
		GLint current = 0;
		glGetIntegerv(GL_CURRENT_PROGRAM, &current);
		m_old = static_cast<GLuint>(current);
		bindShader(program);
	}
	UseShader(UseShader const&) = delete;
	UseShader& operator=(UseShader const&) = delete;
	~UseShader() { glUseProgram(m_old); }

private:
	GLuint m_old;
};
