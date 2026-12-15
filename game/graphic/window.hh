#pragma once

#include "glshader.hh"
#include "glutil.hh"

#include <SDL_events.h>

#include <functional>
#include <memory>

struct SDL_Surface;
struct SDL_Window;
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

	void render(Game &game, std::function<void (void)> drawFunc);
	/// clears window
	void blank();
	/// Initialize VAO and VBO.
	void initBuffers();
	/// swaps buffers
	void swap();
	/// Handle window events
	void event(Uint8 const& eventID, Sint32 const& data1, Sint32 const& data2);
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
	/// Setup everything for drawing a view.
	/// @param num 0 = no stereo, 1 = left eye, 2 = right eye
	void view(unsigned num);
	void updateStereo(float separation);

	struct Backend;
	struct Painter;
	struct SDLSystem {
		SDLSystem();
		~SDLSystem();
	};

	const GLuint vertPos = 0;
	const GLuint vertTexCoord = 1;
	const GLuint vertNormal = 2;
	const GLuint vertColor = 3;
	display::WindowState m_state = display::window_state();
	static GLuint m_ubo;
	static GLuint m_vao;
	static GLuint m_vbo;
	display::Transforms m_transforms = display::transforms();
	std::unique_ptr<FBO> m_fbo;

	// Destroy GL resources before the context, then the window and SDL.

	std::unique_ptr<SDLSystem> m_system;
	std::unique_ptr<SDL_Window, void (*)(SDL_Window*)> screen;
	std::unique_ptr<std::remove_pointer_t<SDL_GLContext> /* SDL_GLContext is a void* */, void (*)(SDL_GLContext)> glContext;
	// Programs must be deleted while the context is still current.
	rust::Box<shaders::Programs> m_programs = shaders::programs(shaderDriver());
	shaders::Handles m_handles{};
};
