#include "glutil.hh"
#include "../log.hh"
#include "performous-core/src/display.rs.h"
#include "window.hh"

namespace glutil {

	static_assert(sizeof(display::Matrices) == 256 && offsetof(display::Matrices, color) == 192);
	static_assert(sizeof(display::StereoParams) == 16 && sizeof(display::LyricColors) == 64);
	static_assert(sizeof(display::DanceNote) == 32 && offsetof(display::DanceNote, position) == 16);

	display::Uniforms const& uniforms() {
		static auto const blocks = [] {
			GLint alignment = 0;
			glGetIntegerv(GL_UNIFORM_BUFFER_OFFSET_ALIGNMENT, &alignment);
			return display::uniforms(static_cast<std::uint32_t>(alignment));
		}();
		return blocks;
	}

	void drawVertices(GLint mode, VertexInfo const* vertices, GLsizei count) {
		GLErrorChecker glerror("VertexArray::draw");
		if (!count) return;

		glBufferData(GL_ARRAY_BUFFER, static_cast<GLsizeiptr>(sizeof(VertexInfo)) * count, vertices, GL_DYNAMIC_DRAW);

		glerror.check("draw arrays");
		glDrawArrays(mode, 0, count);
	}

	namespace {
		void report(display::Diagnostic action, rust::Str label) {
			auto message = display::diagnostic(action, label, glGetError());
			if (!message.empty()) SpdLogger::error(LogSystem::OPENGL, std::string(message));
		}
	}

	GLErrorChecker::GLErrorChecker(rust::Str info) { report(display::Diagnostic::Enter, info); }
	GLErrorChecker::~GLErrorChecker() { report(display::Diagnostic::Leave, ""); }
	void GLErrorChecker::check(rust::Str what) { report(display::Diagnostic::Checkpoint, what); }
}
