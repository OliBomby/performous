#include "glutil.hh"
#include "../log.hh"
#include "video_driver.hh"
#include "window.hh"

namespace glutil {

	GLintptr alignOffset(GLintptr offset) {
		if (Window::bufferOffsetAlignment == -1) {
		glGetIntegerv(GL_UNIFORM_BUFFER_OFFSET_ALIGNMENT, &Window::bufferOffsetAlignment);
		}
		float result;
		result = std::ceil(static_cast<float>(offset) / static_cast<float>(Window::bufferOffsetAlignment));
		result *= static_cast<float>(Window::bufferOffsetAlignment);
		return static_cast<GLintptr>(result);
	}

	void VertexArray::clear() {
		m_vertices.clear();
	}

	void VertexArray::draw(GLint mode) {
		drawVertices(mode, m_vertices.data(), size());
	}

	void VertexArray::drawVertices(GLint mode, VertexInfo const* vertices, GLsizei count) {
		GLErrorChecker glerror("VertexArray::draw");
		if (!count) return;

		glBufferData(GL_ARRAY_BUFFER, static_cast<GLsizeiptr>(stride()) * count, vertices, GL_DYNAMIC_DRAW);

		glerror.check("draw arrays");
		glDrawArrays(mode, 0, count);
	}

	GLErrorChecker::GLErrorChecker(std::string const& info): info(info) {
		stack.push_back(std::string());
		check("before starting");
		stack.back() = info;
	}

	GLErrorChecker::~GLErrorChecker() { check("after finishing"); stack.pop_back(); }

	void GLErrorChecker::check(std::string const& what) {
		GLenum err = glGetError();
		if (err != GL_NO_ERROR) {
			stack.back()= fmt::format("{} {}", info, what);
			// Prefix with all currently active GLErrorChecker contexts
			std::string logmsg;
			for (auto s: stack) fmt::format_to(std::back_inserter(logmsg), "{}: ", s);
			SpdLogger::error(LogSystem::OPENGL, logmsg.append(msg(err)));
		}
		stack.back() = info + " after " + what;
	}

/* static */ std::string GLErrorChecker::msg(GLenum err) {
	switch(err) {
		case GL_NO_ERROR: return std::string();
		case GL_INVALID_ENUM: return "Invalid enum";
		case GL_INVALID_VALUE: return "Invalid value";
		case GL_INVALID_OPERATION: return "Invalid operation";
		case GL_INVALID_FRAMEBUFFER_OPERATION: return "FBO is not complete";
		case GL_STACK_OVERFLOW: return "Stack overflow";
		case GL_STACK_UNDERFLOW: return "Stack underflow";
		case GL_OUT_OF_MEMORY: return "Out of memory";
		default: return "Unknown error";
	}
}

/* static */ thread_local std::vector<std::string> GLErrorChecker::stack;

}
