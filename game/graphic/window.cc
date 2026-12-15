#include "window.hh"
#include "assets.hh"
#include "performous-core/src/display.rs.h"
#include "performous-core/src/shader.rs.h"
#include "rust/cxx.h"
#include "performous-core/src/image.rs.h"

#include "color_trans.hh"
#include "configuration.hh"
#include "controllers.hh"
#include "game.hh"
#include "log.hh"
#include "view_trans.hh"

#include <optional>

#include <SDL.h>
#include <SDL_hints.h>
#include <SDL_video.h>

GLuint Window::m_ubo = 0;
GLuint Window::m_vao = 0;
GLuint Window::m_vbo = 0;

namespace {
	float s_width;
	float s_height;

	// Check the SDL2 constants used in display::context and window_placement.
	static_assert(SDL_GL_ACCELERATED_VISUAL == 15 && SDL_GL_CONTEXT_MAJOR_VERSION == 17 && SDL_GL_CONTEXT_MINOR_VERSION == 18);
	static_assert(SDL_GL_CONTEXT_PROFILE_MASK == 21 && SDL_GL_CONTEXT_PROFILE_CORE == 1);
	static_assert(SDL_GL_CONTEXT_RELEASE_BEHAVIOR == 24 && SDL_GL_CONTEXT_RELEASE_BEHAVIOR_FLUSH == 1);
	static_assert(SDL_GL_RED_SIZE == 0 && SDL_GL_GREEN_SIZE == 1 && SDL_GL_BLUE_SIZE == 2 && SDL_GL_ALPHA_SIZE == 3);
	static_assert(SDL_GL_BUFFER_SIZE == 4 && SDL_GL_DOUBLEBUFFER == 5 && SDL_GL_DEPTH_SIZE == 6);
	static_assert(SDL_WINDOW_OPENGL == 2 && SDL_WINDOW_HIDDEN == 8 && SDL_WINDOW_RESIZABLE == 32);
	static_assert(SDL_WINDOW_ALLOW_HIGHDPI == 0x2000 && SDL_WINDOWPOS_UNDEFINED == 0x1fff0000);

	static_assert(GL_VENDOR == 0x1f00 && GL_RENDERER == 0x1f01 && GL_VERSION == 0x1f02);

}

float screenW() { return s_width; }
float screenH() { return s_height; }

Window::Window(): m_system(desktop_sdl::initialize()) {}

// Rust owns the window and context. Only GL calls and live configuration
// use the native backend during setup and mode changes.
struct Window::Backend final: display::Surface {
	Window& owner;
	explicit Backend(Window& window): owner(window) {}
	bool logical_pixels() const noexcept override {
		return SDL_GetHintBoolean("SDL_HINT_VIDEO_HIGHDPI_DISABLED", SDL_FALSE) != SDL_FALSE;
	}
	bool set_attribute(std::uint32_t id, int value) const noexcept override {
		return SDL_GL_SetAttribute(static_cast<SDL_GLattr>(id), value) == 0;
	}
	bool get_attribute(std::uint32_t id, int& value) const noexcept override {
		return SDL_GL_GetAttribute(static_cast<SDL_GLattr>(id), &value) == 0;
	}
	settings::Registry const& settings() const noexcept override { return *config.live; }
	settings::Item& setting(rust::Str key) override { return config[key]; }
	bool viewport_array() const noexcept override { return epoxy_has_gl_extension("GL_ARB_viewport_array"); }
	int gl_version() const noexcept override { return epoxy_gl_version(); }
	void init_buffers() const override {
		glutil::GLErrorChecker error("Initializing buffers");
		owner.initBuffers();
	}
	rust::Vec<std::uint8_t> gl_info(std::uint32_t field) const override {
		rust::Vec<std::uint8_t> result;
		auto text = glGetString(field);
		if (text) for (; *text; ++text) result.push_back(*text);
		return result;
	}
	void set_canvas(display::Extent canvas) const override {
		s_width = canvas.width;
		s_height = canvas.height;
		if (owner.m_fbo) owner.m_fbo->resize(s_width, 2 * s_height);
	}
};

void Window::start() {
	try {
		m_system->open(Backend(*this), PACKAGE " " VERSION);
	} catch (rust::Error const& e) {
		throw std::runtime_error(e.what());
	}
	createShaders();
	resize();
	m_system->show();
}

Window::~Window() {
	// Window::start may have failed before OpenGL became available.
	if (!m_system->ready() || !m_vao) return;
	m_fbo.reset();  // Release framebuffer objects while the context is current.
	glBindBuffer(GL_ARRAY_BUFFER, 0);
	glBindBuffer(GL_UNIFORM_BUFFER, 0);
	glBindVertexArray(0);
	glDeleteBuffers(1, &m_vbo);
	glDeleteBuffers(1, &m_ubo);
	glDeleteVertexArrays(1, &m_vao);
	m_vao = m_vbo = m_ubo = 0;
}

void Window::createShaders() {
	try {
		auto stereo = display::shader_stereo(config["graphic/stereo3d"], Backend(*this));
		m_handles = m_programs->build(stereo, glutil::uniforms(), assets::installation(), config["game/theme"].enum_name());
	} catch (rust::Error const& e) {
		throw std::runtime_error(e.what());
	}

	// Initialize even the identity matrices before skipping redundant uploads.
	updateTransforms();
	clearLyricHighlight();  // Recolor only highlighted syllables.
	view(0);  // For loading screens
}

void Window::resetShaders() {
	m_handles = {};
	m_programs->reset();
	createShaders();
}

void Window::initBuffers() {
	glGenVertexArrays(1, &Window::m_vao); // Create VAO.
	glBindVertexArray(Window::m_vao);
	glGenBuffers(1, &Window::m_vbo); // Create VBO.
	glGenBuffers(1, &Window::m_ubo); // Create UBO.
	// Allocate the UBO storage once, for all uniform blocks. Its initial contents are undefined;
	// createShaders() writes defaults into any block that is not otherwise written before use.
	glBindBuffer(GL_UNIFORM_BUFFER, Window::m_ubo);
	glBufferData(GL_UNIFORM_BUFFER, glutil::uniforms().size, nullptr, GL_DYNAMIC_DRAW);

	GLsizei stride = sizeof(glutil::VertexInfo);
	glBindBuffer(GL_ARRAY_BUFFER, Window::m_vbo);

	glEnableVertexAttribArray(vertPos);
	glVertexAttribPointer(vertPos, 3, GL_FLOAT, GL_FALSE, stride, (void *)offsetof(glutil::VertexInfo, position));
	glEnableVertexAttribArray(vertTexCoord);
	glVertexAttribPointer(vertTexCoord, 2, GL_FLOAT, GL_FALSE, stride, (void *)offsetof(glutil::VertexInfo, uv));
	glEnableVertexAttribArray(vertNormal);
	glVertexAttribPointer(vertNormal, 3, GL_FLOAT, GL_FALSE, stride, (void *)offsetof(glutil::VertexInfo, normal));
	glEnableVertexAttribArray(vertColor);
	glVertexAttribPointer(vertColor, 4, GL_FLOAT, GL_FALSE, stride, (void *)offsetof(glutil::VertexInfo, color));
}

void Window::blank() {
	glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
}

void Window::updateStereo(float sepFactor) {
	try {
		auto stereo = display::stereo_params(sepFactor);
		glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().stereo, sizeof(stereo), &stereo);
	} catch(...) {}  // Not fatal if 3d shader is missing
}

void Window::updateColor() {
	auto const& color = m_transforms.current.color;
	glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().color, sizeof(color), &color);
}

void Window::updateLyricHighlight(display::LyricColors const& colors) {
	glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().lyrics, sizeof(colors), &colors);
}

void Window::clearLyricHighlight() {
	updateLyricHighlight(display::no_highlight());
}

void Window::updateTransforms() {
	auto const& matrices = m_transforms.current;
	glBufferSubData(GL_UNIFORM_BUFFER, 0, sizeof(matrices), &matrices);
}

struct Window::Painter final: display::RenderTarget {
	Window& window;
	Game& game;
	desktop::Layer layer;
	glutil::GLErrorChecker& glerror;
	std::optional<UseTexture> texture;

	Painter(Window& w, Game& g, desktop::Layer l, glutil::GLErrorChecker& e):
	  window(w), game(g), layer(l), glerror(e) {}

	void notice(rust::Str message) override { game.flashMessage(std::string(message)); }

	void setup(bool stereo) override {
		glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
		window.updateStereo(stereo ? display::configured_separation(*config.live) : 0.0f);
		glerror.check("setup");
	}

	void direct(bool split) override {
		window.view(split);
		game.drawScreen(layer);
	}

	void render_buffer() override {
		glerror.check("FBO");
		auto& fbo = window.getFBO();
		{
			UseFBO bind(fbo);
			window.blank();
			window.view(0);
			float height = fbo.height() / 2;
			glViewportIndexedf(1, 0, height, fbo.width(), height);
			glViewportIndexedf(2, 0, 0, fbo.width(), height);
			game.drawScreen(layer);
		}
		glerror.check("Render to FBO");
	}

	display::Extent composite() override {
		auto& fbo = window.getFBO();
		texture.emplace(game.getWindow(), fbo.getTexture());
		window.view(0);
		glDisable(GL_BLEND);
		window.updateStereo(0.0f);
		glerror.check("FBO->FB setup");
		return {fbo.width(), fbo.height()};
	}

	void draw_eye(display::Eye const& eye) override {
		ColorTrans color(game.getWindow(), eye.matrix);
		if (eye.additive) {
			glEnable(GL_BLEND);
			glBlendFunc(GL_ONE, GL_ONE);
		}
		window.getFBO().getTexture().drawQuad(game.getWindow(), eye.quad);
	}
};

void Window::render(Game& game, desktop::Layer layer) {
	glutil::GLErrorChecker glerror("Window::render");
	ViewTrans trans(*this);
	Painter painter(*this, game, layer, glerror);
	try {
		display::render_window(painter, Backend(*this), m_system->fullscreen());
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
}

void Window::view(unsigned num) {
	glutil::GLErrorChecker glerror("Window::view");
	// Set flags
	glClearColor (0.0f, 0.0f, 0.0f, 1.0f);
	glDisable(GL_DEPTH_TEST);
	glDisable(GL_CULL_FACE);
	glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	glEnable(GL_BLEND);
	if (GL_EXT_framebuffer_sRGB) glEnable(GL_FRAMEBUFFER_SRGB);
	glerror.check("setup");
	bindShader(m_handles.color);
	// Setup views (with black bars for cropping)
	int nativeW, nativeH;
	m_system->native_size(nativeW, nativeH);
	auto views = display::viewports(nativeW, nativeH, {s_width, s_height}, num != 0);
	s_width = views.canvas.width;
	s_height = views.canvas.height;
	if (num == 0) {
		glViewport(static_cast<GLint>(views.x), static_cast<GLint>(views.y),
			static_cast<GLint>(views.eye.width), static_cast<GLint>(views.eye.height));
	} else {
		glViewportIndexedf(1, views.x, views.y, views.eye.width, views.eye.height);
		glViewportIndexedf(2, 0, 0, views.eye.width, views.eye.height);
	}
}

void Window::swap() {
	m_system->swap();
}

desktop::PlatformInput Window::pollInput(input::ControllerState& controllers, std::int64_t time, bool keysOnly) {
	Backend backend(*this);
	return m_system->poll_input(backend, controllers, time, keysOnly);
}

FBO& Window::getFBO() {
	if (!m_fbo) {
		m_fbo = std::make_unique<FBO>(*this, s_width, (2 * s_height));
	}
	return *m_fbo;
}

void Window::resize() {
	Backend backend(*this);
	m_system->apply_mode(backend);
}

void Window::screenshot() {
	int nativeW, nativeH;
	m_system->native_size(nativeW, nativeH);
	auto pixels = images::screenshot_buffer(nativeW, nativeH);
	glReadPixels(0, 0, nativeW, nativeH, GL_RGB, GL_UNSIGNED_BYTE, pixels.data());
	auto path = images::save_screenshot(assets::bytes(PathCache::getHomeDir().u8string()),
		{static_cast<unsigned>(nativeW), static_cast<unsigned>(nativeH)}, {pixels.data(), pixels.size()});
	SpdLogger::info(LogSystem::OPENGL, "Screenshot taken, file={} ({}x{}).",
		assets::path({path.data(), path.size()}), nativeW, nativeH);
}
