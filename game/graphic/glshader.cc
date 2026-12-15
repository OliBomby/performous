#include "glshader.hh"

#include "performous-core/src/display.rs.h"
#include "window.hh"
#include "../assets.hh"
#include "../log.hh"
#include <algorithm>
#include <stdexcept>

namespace {
	static_assert(GL_GEOMETRY_SHADER == 0x8dd9 && GL_VERTEX_SHADER == 0x8b31 && GL_FRAGMENT_SHADER == 0x8b30);

	struct OpenGL final: shaders::Driver {
		rust::Vec<std::uint8_t> read_source(shaders::Source const& source) const override {
			auto filename = findFile(std::string(source.file));
			SpdLogger::info(LogSystem::OPENGL, "Compiling shader {}", filename);
			return source.read(assets::bytes(filename.u8string()));
		}

		GLenum error() const noexcept override { return glGetError(); }
		GLuint new_stage(GLenum type) const noexcept override { return glCreateShader(type); }
		void upload(GLuint id, rust::Slice<std::uint8_t const> bytes) const override {
			if (bytes.empty() || bytes[bytes.size() - 1] != 0) throw std::invalid_argument("Unterminated shader source");
			auto code = reinterpret_cast<char const*>(bytes.data());
			glShaderSource(id, 1, &code, nullptr);
		}
		void compile(GLuint id) const noexcept override { glCompileShader(id); }
		bool compiled(GLuint id) const noexcept override {
			GLint status = GL_FALSE;
			glGetShaderiv(id, GL_COMPILE_STATUS, &status);
			return status == GL_TRUE;
		}
		GLuint new_program() const noexcept override { return glCreateProgram(); }
		void attach(GLuint program, GLuint stage) const noexcept override { glAttachShader(program, stage); }
		void link(GLuint program) const noexcept override { glLinkProgram(program); }
		void detach(GLuint program, GLuint stage) const noexcept override { glDetachShader(program, stage); }
		bool linked(GLuint id) const noexcept override {
			GLint status = GL_FALSE;
			glGetProgramiv(id, GL_LINK_STATUS, &status);
			return status == GL_TRUE;
		}
		rust::Vec<std::uint8_t> info(GLuint id) const override {
			GLint capacity = 0;
			if (glIsShader(id)) glGetShaderiv(id, GL_INFO_LOG_LENGTH, &capacity);
			else glGetProgramiv(id, GL_INFO_LOG_LENGTH, &capacity);
			if (capacity <= 0) return {};
			rust::Vec<std::uint8_t> bytes;
			bytes.reserve(static_cast<std::size_t>(capacity));
			for (GLint i = 0; i < capacity; ++i) bytes.push_back(0);
			GLsizei length = 0;
			auto out = reinterpret_cast<GLchar*>(bytes.data());
			if (glIsShader(id)) glGetShaderInfoLog(id, capacity, &length, out);
			else glGetProgramInfoLog(id, capacity, &length, out);
			bytes.truncate(static_cast<std::size_t>(std::clamp(length, 0, capacity)));
			return bytes;
		}
		void activate(GLuint program, bool blocks) const noexcept override {
			glUseProgram(program);
			if (blocks) glBindBuffer(GL_UNIFORM_BUFFER, Window::UBO());
		}
		void bind_block(GLuint program, rust::Str name, GLuint slot, std::size_t offset, std::size_t size) const override {
			auto index = glGetUniformBlockIndex(program, std::string(name).c_str());
			if (index == GL_INVALID_INDEX) return;
			glutil::GLErrorChecker ec("Shader::bindUniformBlocks");
			ec.check("glBindBufferRange()");
			glBindBufferRange(GL_UNIFORM_BUFFER, slot, Window::UBO(), static_cast<GLintptr>(offset), static_cast<GLsizeiptr>(size));
			ec.check("glUniformBlockBinding()");
			glUniformBlockBinding(program, index, slot);
		}
		GLint location(GLuint program, rust::Str name) const override {
			return glGetUniformLocation(program, std::string(name).c_str());
		}
		void delete_stage(GLuint id) const noexcept override { glDeleteShader(id); }
		void delete_program(GLuint id) const noexcept override { glDeleteProgram(id); }
	};
}

std::unique_ptr<shaders::Driver> shaderDriver() {
	return std::make_unique<OpenGL>();
}
