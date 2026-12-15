#pragma once

#include "glshader.hh"
#include "glutil.hh"
#include "performous-core/src/sdl.rs.h"

#include <cstdint>
#include <memory>

namespace desktop { enum class Layer: std::uint8_t; }
class FBO;
class Game;

float screenW();
float screenH();
static inline float virtH() { return float(screenH()) / screenW(); }

/// handles the window
class Window {

  public:
	Window();
	~Window();

	void start();
	void shutdown();

	void render(Game& game, desktop::Layer layer);
	/// clears window
	void blank();
	/// Initialize VAO and VBO.
	void initBuffers();
	/// swaps buffers
	void swap();
	desktop::PlatformInput pollInput(input::ControllerState& controllers, std::int64_t time, bool keysOnly);
	cli::TestEvent pollTest() { return m_system->poll_test(); }
	/// Resize window (contents) / toggle full screen according to config.
	void resize();
	/// take a screenshot
	void screenshot();

	/// Return reference to Uniform Buffer Object.
	static GLuint const& UBO() { return Window::m_ubo; }
	/// Return reference to Vertex Array Object.
	GLuint const& VAO() const { return Window::m_vao; }
	/// Return reference to Vertex Buffer Object.
	GLuint const& VBO() const { return Window::m_vbo; }
	FBO& getFBO();

	shaders::Handles const& programs() const { return m_handles; }
	void createShaders();
	void resetShaders();
	void updateColor();
	void updateLyricHighlight(display::LyricColors const& colors);
	/// Disable lyric recolouring: core.frag recolours texels matching origFill/origStroke, and no texel can match a negative colour (issue #723)
	void clearLyricHighlight();
	void updateTransforms();

  private:
	friend class Transform;
	friend class ViewTrans;
	friend struct ColorTrans;
	friend struct TextRenderer;
	/// Setup everything for drawing a view.
	/// @param num 0 = no stereo, 1 = left eye, 2 = right eye
	void view(unsigned num);
	void updateStereo(float separation);

	struct Backend;
	struct Painter;

	const GLuint vertPos = 0;
	const GLuint vertTexCoord = 1;
	const GLuint vertNormal = 2;
	const GLuint vertColor = 3;
	static GLuint m_ubo;
	static GLuint m_vao;
	static GLuint m_vbo;
	display::Transforms m_transforms = display::transforms();
	std::unique_ptr<FBO> m_fbo;

	// Destroy GL resources before the context, then the window and SDL.

	rust::Box<desktop_sdl::System> m_system;
	// Programs must be deleted while the context is still current.
	rust::Box<shaders::Programs> m_programs = shaders::programs(shaderDriver());
	shaders::Handles m_handles{};
};
