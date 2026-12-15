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

	void render(Game& game, desktop::Layer layer);
	/// clears window
	void blank();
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

	shaders::Handles const& programs() const { return m_handles; }
	void resetShaders();
	void updateColor();
	void updateLyricHighlight(display::LyricColors const& colors);
	/// Disable lyric recolouring: core.frag recolours texels matching origFill/origStroke, and no texel can match a negative colour (issue #723)
	void clearLyricHighlight();
	void updateTransforms();

  private:
	friend struct TextRenderer;
	void view(bool split);
	void applyView(display::Viewports const& views, bool split, GLuint program);
	void updateStereo(float separation);

	struct Backend;
	struct Painter;

	static GLuint m_ubo;
	static GLuint m_vao;
	static GLuint m_vbo;
	display::Transforms m_transforms = display::transforms();
	std::unique_ptr<FBO> m_fbo;

	rust::Box<desktop_sdl::System> m_system;
	shaders::Handles m_handles{};
};
