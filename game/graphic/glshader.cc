#include "glshader.hh"

#include "glutil.hh"
#include "video_driver.hh"
#include "window.hh"
#include "../log.hh"

#include "../assets.hh"
#include "performous-core/src/shader.rs.h"
#include <algorithm>
#include <stdexcept>

using namespace glutil;

/// Dumps Shader/Program InfoLog
void Shader::dumpInfoLog(GLuint id) {
	GLint maxLength = 0;

	if (glIsShader(id)) glGetShaderiv(id, GL_INFO_LOG_LENGTH, &maxLength);
	else glGetProgramiv(id, GL_INFO_LOG_LENGTH, &maxLength);

	if (maxLength <= 0) return;
	std::vector<GLchar> log(static_cast<std::size_t>(maxLength));
	GLsizei length = 0;
	if (glIsShader(id)) glGetShaderInfoLog(id, maxLength, &length, log.data());
	else glGetProgramInfoLog(id, maxLength, &length, log.data());
	if (length <= 0) return;
	auto message = shaders::diagnostic(name, {reinterpret_cast<std::uint8_t const*>(log.data()),
		static_cast<std::size_t>(std::min(length, maxLength))}, SpdLogger::newLineDec);
	if (!message.empty()) SpdLogger::error(LogSystem::OPENGL, "{}", std::string(message));
}

void Shader::bindUniformBlocks() {
	glUseProgram(program);
	glBindBuffer(GL_UNIFORM_BUFFER, Window::UBO());
	// Keep the UBO allocated in Window::initBuffers. Reallocation here
	// discards the lyric colors initialized for the other programs.
	auto bind = [this](char const* block, GLuint binding, GLintptr offset, GLsizeiptr size) {
		GLuint index = glGetUniformBlockIndex(program, block);
		if (index == GL_INVALID_INDEX) return;
		glutil::GLErrorChecker ec("Shader::bindUniformBlocks");
		ec.check("glBindBufferRange()");
		glBindBufferRange(GL_UNIFORM_BUFFER, binding, Window::UBO(), offset, size);
		ec.check("glUniformBlockBinding()");
		glUniformBlockBinding(program, index, binding);
	};
	bind("shaderMatrices", 7, shaderMatrices::offset(), sizeof(shaderMatrices));
	bind("stereoParams", 8, stereo3dParams::offset(), sizeof(stereo3dParams));
	bind("lyricColors", 9, lyricColorUniforms::offset(), sizeof(lyricColorUniforms));
	bind("danceNote", 10, danceNoteUniforms::offset(), sizeof(danceNoteUniforms));
}

Shader::Shader(std::string const& name): name(name), program(0) {}

Shader::~Shader() {
	glDeleteProgram(program);
	std::for_each(shader_ids.begin(), shader_ids.end(), glDeleteShader);
}

void Shader::compile(shaders::Source const& source) {
	auto filename = findFile(std::string(source.file));
	SpdLogger::info(LogSystem::OPENGL, "Compiling shader {}", filename);
	auto bytes = source.read(assets::bytes(filename.u8string()));
	GLenum type;
	switch (source.stage) {
		case shaders::Stage::Geometry: type = GL_GEOMETRY_SHADER; break;
		case shaders::Stage::Vertex: type = GL_VERTEX_SHADER; break;
		case shaders::Stage::Fragment: type = GL_FRAGMENT_SHADER; break;
		default: throw std::logic_error("Unknown shader stage");
	}
	glutil::GLErrorChecker ec("Shader::compile");
	// Keep ownership even when the driver rejects a shader or reporting fails.
	shader_ids.reserve(3);
	GLuint id = glCreateShader(type);
	if (!id) throw std::runtime_error(filename.filename().string() + ": Couldn't create shader.");
	shader_ids.push_back(id);
	ec.check("glCreateShader");
	auto code = reinterpret_cast<char const*>(bytes.data());
	glShaderSource(id, 1, &code, nullptr);
	ec.check("glShaderSource");
	glCompileShader(id);
	ec.check("glCompileShader");
	GLint status = GL_FALSE;
	glGetShaderiv(id, GL_COMPILE_STATUS, &status);
	dumpInfoLog(id);
	if (status != GL_TRUE) throw std::runtime_error(filename.filename().string() + ": Shader compile error.");
}

Shader& Shader::link() {
	glutil::GLErrorChecker ec("Shader::link");
	if (program) throw std::runtime_error("Shader already linked.");
	// Create the program id
	program = glCreateProgram();
	ec.check("glCreateProgram");
	if (program == 0) {
		throw std::runtime_error("Couldn't create shader program.");
	}
	// Attach all compiled shaders to it
	for (auto id : shader_ids) glAttachShader(program, id);
	ec.check("glAttachShader");

	// Link and check status
	glLinkProgram(program);

	// always detach shaders, linked or not, they need to be detached
	for (auto id : shader_ids) glDetachShader(program, id);

	GLint status = GL_FALSE;
	glGetProgramiv(program, GL_LINK_STATUS, &status);
	dumpInfoLog(program);
	if (status != GL_TRUE) {
		throw std::runtime_error("Something went wrong linking the shader program.");
	}
	ec.check("glLinkProgram");

	return *this;
}


Shader& Shader::bind() {
	glutil::GLErrorChecker ec("Shader::bind");
	glUseProgram(program);
	return *this;
}


Uniform Shader::operator[](const std::string& uniform) {
	bind();
	// Try to use a cached value
	auto it = uniforms.find(uniform);
	if (it != uniforms.end()) return Uniform(it->second);
	// Get the value and cache it
	GLint var = glGetUniformLocation(program, uniform.c_str());
	if (var == -1) throw std::logic_error("GLSL shader '" + name + "' uniform variable '" + uniform + "' not found.");
	return Uniform(uniforms[uniform] = var);
}
