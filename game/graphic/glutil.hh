#pragma once


#include "../color.hh"
#include "performous-core/src/textures.rs.h"
#include "performous-core/src/display.rs.h"
#include "glmath.hh"
#include <epoxy/gl.h>
#include <string>
#include <iostream>
#include <vector>

namespace glutil {

	using VertexInfo = textures::Vertex;
	display::Uniforms const& uniforms();

	// Rust produces the interleaved vertices for every draw.
	void drawVertices(GLint mode, VertexInfo const* vertices, GLsizei count);

	/// Wrapper struct for RAII
	struct UseDepthTest {
		/// enable depth test (for 3d objects)
		UseDepthTest() {
			glClear(GL_DEPTH_BUFFER_BIT);
			glEnable(GL_DEPTH_TEST);
		}
		~UseDepthTest() {
			glDisable(GL_DEPTH_TEST);
		}
	};

	/// Checks for OpenGL error and displays it with given location info
	class GLErrorChecker {
	public:
		explicit GLErrorChecker(rust::Str info);
		GLErrorChecker(GLErrorChecker const&) = delete;
		GLErrorChecker& operator=(GLErrorChecker const&) = delete;
		~GLErrorChecker();
		void check(rust::Str what = "check()");
	};
}


