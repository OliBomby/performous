#include "window.hh"
#include "assets.hh"
#include "performous-core/src/display.rs.h"
#include "performous-core/src/shader.rs.h"
#include <vector>
#include "performous-core/src/image.rs.h"

#include "color_trans.hh"
#include "configuration.hh"
#include "game.hh"
#include "log.hh"
#include "platform.hh"
#include "view_trans.hh"
#include "video_driver.hh"

#include <SDL.h>
#include <SDL_hints.h>
#include <SDL_rect.h>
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

	struct GLAttributes {
		display::Context const& setup;
		explicit GLAttributes(display::Context const& request): setup(request) {
			for (auto const& attr: setup.attributes)
				if (SDL_GL_SetAttribute(static_cast<SDL_GLattr>(attr.id), attr.value))
					SpdLogger::warn(LogSystem::OPENGL, "Error setting GLattr {}", std::string(attr.label));
		}
		~GLAttributes() {
			// Check after context creation, in reverse order as before.
			for (auto it = setup.attributes.rbegin(); it != setup.attributes.rend(); ++it) {
				int value = 0;
				if (SDL_GL_GetAttribute(static_cast<SDL_GLattr>(it->id), &value) || value != it->value)
					SpdLogger::warn(LogSystem::OPENGL, "Error setting GLattr {}. Value requested={}, Value received={}", std::string(it->label), it->value, value);
			}
		}
	};

	std::pair<int, int> nativeSize(SDL_Window* window) {
		int width, height;
		if (SDL_GetHintBoolean("SDL_HINT_VIDEO_HIGHDPI_DISABLED", SDL_FALSE))
			SDL_GetWindowSize(window, &width, &height);
		else SDL_GL_GetDrawableSize(window, &width, &height);
		return {width, height};
	}
}

float screenW() { return s_width; }
float screenH() { return s_height; }

Window::Window()
: screen(nullptr, &SDL_DestroyWindow), glContext(nullptr, &SDL_GL_DeleteContext) {
	m_system = std::make_unique<SDLSystem>();
}

void Window::start() {
	SDL_JoystickEventState(SDL_ENABLE);
	bool highDpi = config["graphic/highdpi"].b();
	auto setup = display::context(highDpi);
	{
		SDL_SetHintWithPriority("SDL_HINT_VIDEO_HIGHDPI_DISABLED", "0", SDL_HINT_DEFAULT);
		GLAttributes attributes(setup);
		if (!highDpi) SDL_SetHintWithPriority("SDL_HINT_VIDEO_HIGHDPI_DISABLED", "1", SDL_HINT_OVERRIDE);
		int width = config["graphic/window_width"].i();
		int height = config["graphic/window_height"].i();
		int windowPosX = config["graphic/window_pos_x"].i();
		int windowPosY = config["graphic/window_pos_y"].i();
		int displayCount = SDL_GetNumVideoDisplays();
		if (displayCount <= 0) {
			throw std::runtime_error(std::string("video/error: SDL_GetNumVideoDisplays failed: ") + SDL_GetError());
		}
		std::vector<display::Rect> displays;
		for (int index = 0; index < displayCount; ++index) {
			SDL_Rect bounds;
			if (SDL_GetDisplayBounds(index, &bounds) != 0)
				throw std::runtime_error(std::string("video/error: SDL_GetDisplayBounds failed: ") + SDL_GetError());
			displays.push_back({bounds.x, bounds.y, bounds.w, bounds.h});
		}
		auto placement = display::window_placement({displays.data(), displays.size()}, {windowPosX, windowPosY, width, height});
		auto win = placement.window;
		if (placement.moved)
			SpdLogger::info(LogSystem::OPENGL, "Previous window position outside of current display set-up; resetting origin to: {},{}", placement.origin_x, placement.origin_y);
		if (placement.resized)
			SpdLogger::info(LogSystem::OPENGL, "Previous window size larger than current display set-up; resetting to: {}x{}", win.width, win.height);
		SpdLogger::notice(LogSystem::OPENGL, "Creating window, dimensions={}x{} on screen coordinates={},{}", win.width, win.height, win.x, win.y);
		screen.reset(SDL_CreateWindow(PACKAGE " " VERSION, win.x, win.y, win.width, win.height, setup.flags));
		if (!screen) {
			throw std::runtime_error(std::string("SDL_CreateWindow failed: ") + SDL_GetError());
		}
		m_shaderManager = std::make_unique<ShaderManager>();
		glContext.reset(SDL_GL_CreateContext(screen.get()));
		if (glContext == nullptr) throw std::runtime_error(std::string("SDL_GL_CreateContext failed with error: ") + SDL_GetError());
		if (epoxy_gl_version() < setup.version) throw std::runtime_error("Performous needs at least OpenGL 3.3+ Core profile to run.");
		glutil::GLErrorChecker error("Initializing buffers");
		{
			initBuffers();
		}
	}
	SDL_SetWindowMinimumSize(screen.get(), setup.min_width, setup.min_height);
	SDL_GetWindowPosition(screen.get(), &m_state.x, &m_state.y);
	// Dump some OpenGL info
	std::string glVendor{reinterpret_cast<const char*>(glGetString(GL_VENDOR))};
	std::string glVersion{reinterpret_cast<const char*>(glGetString(GL_VERSION))};
	std::string glRenderer{reinterpret_cast<const char*>(glGetString(GL_RENDERER))};
	SpdLogger::info(LogSystem::OPENGL,
		"\n"
		"{3}GL_VENDOR: {0}.\n"
		"{3}GL_VERSION: {1}.\n"
		"{3}GL_RENDERER: {2}.",
		glVendor,
		glVersion,
		glRenderer,
		SpdLogger::newLineDec
		);
	createShaders();
	resize();
	SDL_ShowWindow(screen.get());
}

Window::~Window() {
	// Window::start may have failed before OpenGL became available.
	if (!glContext || !m_vao) return;
	m_fbo.reset();  // Members are destroyed after glContext is deleted (declaration order): free GL objects while it is current
	glBindBuffer(GL_ARRAY_BUFFER, 0);
	glBindBuffer(GL_UNIFORM_BUFFER, 0);
	glBindVertexArray(0);
	glDeleteBuffers(1, &m_vbo);
	glDeleteBuffers(1, &m_ubo);
	glDeleteVertexArrays(1, &m_vao);
	m_vao = m_vbo = m_ubo = 0;
}

void Window::createShaders() {
	auto& stereo = config["graphic/stereo3d"].b();
	if (stereo && !epoxy_has_gl_extension("GL_ARB_viewport_array")) {
		SpdLogger::warning(LogSystem::OPENGL, "Stereo3D was enabled but the 'GL_ARB_viewport_array' extension is unsupported; will now disable Stereo3D.");
		stereo = false;
	}
	for (auto const& source: shaders::sources(stereo)) {
		auto& program = shader(std::string(source.program));
		program.compile(source);
		if (source.stage == shaders::Stage::Fragment) program.link().bindUniformBlocks();
	}

	// Initialize even the identity matrices before skipping redundant uploads.
	updateTransforms();
	clearLyricHighlight();  // Nothing is recoloured until LyricColorTrans sets real lyric colours
	view(0);  // For loading screens
}

Shader& Window::shader(std::string const& name) {
	return m_shaderManager->createOrGet(name);
}

void Window::resetShaders() {
	m_shaderManager->resetShaders();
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

void Window::render(Game &game, std::function<void (void)> drawFunc) {
	glutil::GLErrorChecker glerror("Window::render");
	auto& window = game.getWindow();
	ViewTrans trans(*this);  // Default frustum
	bool requested = config["graphic/stereo3d"].b();
	auto type = config["graphic/stereo3dtype"].ui();
	static bool warned = false;
	auto stereo = display::stereo(requested, requested && epoxy_has_gl_extension("GL_ARB_viewport_array"), type, m_state.fullscreen, warned);
	if (stereo.warn) {
		SpdLogger::warning(LogSystem::OPENGL, "Your GPU does not support Stereo3D mode (OpenGL extension ARB_viewport_array is required)");
		game.flashMessage("Your GPU does not support Stereo3D mode");
	}

	glBlendFunc(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
	updateStereo(stereo.enabled ? getSeparation() : 0.0f);
	glerror.check("setup");
	// Can we do direct to framebuffer rendering (no FBO)?
	if (!stereo.composite) {
		view(stereo.enabled);
		drawFunc();
		return;
	}
	// Render both eyes to FBO (full resolution top/bottom for anaglyph)

	glerror.check("FBO");
	{
		UseFBO user(getFBO());
		blank();
		view(0);
		glViewportIndexedf(1, 0, (getFBO().height() / 2), getFBO().width(), (getFBO().height() / 2));
		glViewportIndexedf(2, 0, 0, getFBO().width(), (getFBO().height() / 2));
		drawFunc();
	}
	glerror.check("Render to FBO");
	// Render to actual framebuffer from FBOs
	UseTexture use(window, getFBO().getTexture());
	view(0);  // Viewport for drawable area
	glDisable(GL_BLEND);
	updateStereo(0.0f);  // Disable stereo mode while we composite
	glerror.check("FBO->FB setup");
	for (int num = 0; num < 2; ++num) {
		auto eye = display::composite_eye(type, num == 1, {getFBO().width(), getFBO().height()});
		ColorTrans c(window, eye.matrix);
		if (eye.additive) {
			// Right eye blends over the left eye
			glEnable(GL_BLEND);
			glBlendFunc(GL_ONE, GL_ONE);
		}
		getFBO().getTexture().drawQuad(window, eye.quad);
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
	shader("color").bind();
	// Setup views (with black bars for cropping)
	auto [nativeW, nativeH] = nativeSize(screen.get());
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
	SDL_GL_SwapWindow(screen.get());
}

void Window::event(Uint8 const& eventID, Sint32 const& data1, Sint32 const& data2) {
	static_assert(SDL_WINDOWEVENT_SHOWN == 1 && SDL_WINDOWEVENT_MOVED == 4 &&
		SDL_WINDOWEVENT_RESIZED == 5 && SDL_WINDOWEVENT_SIZE_CHANGED == 6 &&
		SDL_WINDOWEVENT_MAXIMIZED == 8 && SDL_WINDOWEVENT_RESTORED == 9);
	using display::WindowAction;
	switch (m_state.event(eventID, Platform::defaults().macos)) {
		case WindowAction::SavePosition:
			config["graphic/window_pos_x"].i() = data1;
			config["graphic/window_pos_y"].i() = data2;
			break;
		case WindowAction::Maximize: config["graphic/fullscreen"].b() = true; break;
		case WindowAction::Restore: config["graphic/fullscreen"].b() = false; break;
		case WindowAction::Ignore: break;
	}
}

FBO& Window::getFBO() {
	if (!m_fbo) {
		m_fbo = std::make_unique<FBO>(*this, s_width, (2 * s_height));
	}
	return *m_fbo;
}

void Window::resize() {
	auto plan = m_state.resize(config["graphic/fullscreen"].b());
	if (plan.toggle) {
		SpdLogger::info(LogSystem::OPENGL, fmt::runtime("Toggle into {} MODE"), m_state.fullscreen ? "FULL SCREEN" : "WINDOWED");
		auto ret = SDL_SetWindowFullscreen(screen.get(), (m_state.fullscreen ? SDL_WINDOW_FULLSCREEN_DESKTOP : 0 ));
		if (ret < 0) SpdLogger::error(LogSystem::OPENGL, "SDL_SetWindowFullscreen error code={}", ret);
	}
	if (plan.restore) {
		int w = config["graphic/window_width"].i();
		int h = config["graphic/window_height"].i();
		SpdLogger::debug(LogSystem::OPENGL, "Restoring window size={}x{} at position={},{}", w, h, m_state.x, m_state.y);
		SDL_SetWindowSize(screen.get(), w, h);
		SDL_SetWindowPosition(screen.get(), m_state.x, m_state.y);
	}
	if (!plan.update) return;
	// Get nominal window dimensions
	int w, h;
	SDL_GetWindowSize(screen.get(), &w, &h);
	if (m_state.fullscreen) {
		SDL_ShowCursor(SDL_DISABLE);
		SDL_DisableScreenSaver();
	} else {
		SDL_ShowCursor(SDL_TRUE);
		SDL_EnableScreenSaver();
		config["graphic/window_width"].i() = w;
		config["graphic/window_height"].i() = h;
		SDL_GetWindowPosition(screen.get(), &m_state.x, &m_state.y);
	}
	// Get actual resolution
	auto [nativeW, nativeH] = nativeSize(screen.get());
	auto canvas = display::drawable(nativeW, nativeH);
	s_width = canvas.width;
	s_height = canvas.height;
	std::string message{fmt::format("Window size={}x{}", w, h)};
	if (w != nativeW) {
		fmt::format_to(std::back_inserter(message), " (HiDPI {}x{})", nativeW, nativeH);
	}
	fmt::format_to(std::back_inserter(message), ", rendering in={}x{}.", s_width, s_height);
	SpdLogger::info(LogSystem::OPENGL, message);
	if (m_fbo) {
		m_fbo->resize(s_width, 2 * s_height);
	}
}

void Window::screenshot() {
	auto [nativeW, nativeH] = nativeSize(screen.get());
	auto pixels = images::screenshot_buffer(nativeW, nativeH);
	glReadPixels(0, 0, nativeW, nativeH, GL_RGB, GL_UNSIGNED_BYTE, pixels.data());
	auto path = images::save_screenshot(assets::bytes(PathCache::getHomeDir().u8string()),
		{static_cast<unsigned>(nativeW), static_cast<unsigned>(nativeH)}, {pixels.data(), pixels.size()});
	SpdLogger::info(LogSystem::OPENGL, "Screenshot taken, file={} ({}x{}).",
		assets::path({path.data(), path.size()}), nativeW, nativeH);
}

Window::SDLSystem::SDLSystem() {
	if (SDL_Init(SDL_INIT_VIDEO|SDL_INIT_JOYSTICK))
		throw std::runtime_error(std::string("SDL_Init failed: ") + SDL_GetError());
}

Window::SDLSystem::~SDLSystem() {
	SDL_Quit();
}
