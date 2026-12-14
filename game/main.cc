#include "backgrounds.hh"
#include "chrono.hh"
#include "config.hh"
#include "controllers.hh"
#include "database.hh"
#include "engine.hh"
#include "fs.hh"
#include "graphic/glutil.hh"
#include "i18n.hh"
#include "log.hh"
#include "platform.hh"
#include "screen.hh"
#include "songs.hh"
#include "graphic/window.hh"
#include "webcam.hh"
#include "webserver.hh"

// Screens
#include "screen_intro.hh"
#include "screen_songs.hh"
#include "screen_sing.hh"
#include "screen_practice.hh"
#include "screen_audiodevices.hh"
#include "screen_paths.hh"
#include "screen_players.hh"
#include "screen_playlist.hh"

#include "performous-core/src/cli.rs.h"
#include <boost/predef/os/windows.h>
#include <cstring>
#include <fmt/format.h>
#include <SDL.h>
#include <spdlog/spdlog.h>

#include <cstdlib>
#include <cstdint>
#include <csignal>
#include <exception>
#include <iostream>
#include <mutex>
#include <optional>
#include <string>
#include <thread>
#include <vector>

static void checkEvents(Game& gm, Time eventTime) {
	Window& window = gm.window();
	SDL_Event event;
	while (SDL_PollEvent(&event) == 1) {
		// Let the navigation system grab any and all SDL events
		gm.controllers.pushEvent(event, eventTime);
		auto type = event.type;
		if (type == SDL_WINDOWEVENT) window.event(event.window.event, event.window.data1, event.window.data2);
		if (type == SDL_QUIT) gm.finished();
		if (type == SDL_KEYDOWN) {
			auto const& sym = event.key.keysym;
			switch (gm.runtime().key(sym.scancode, sym.mod, Platform::shortcutModifier())) {
				case desktop::Key::Fullscreen:
					config["graphic/fullscreen"].b() = !config["graphic/fullscreen"].b();
					continue;
				case desktop::Key::Handled: continue;
				case desktop::Key::Forward: break;
			}
		}
		// Screens always receive SDL events that were not already handled here
		gm.getCurrentScreen()->manageEvent(event);
	}
	for (input::NavEvent event; gm.controllers.getNav(event); ) {
		auto volume = gm.runtime().volume(event.button);
		if (volume.direction) {
			auto& item = config[volume.music ? "audio/music_volume" : "audio/preview_volume"];
			if (volume.direction > 0) ++item; else --item;
			gm.flashMessage(item.getShortDesc() + ": " + item.getValue());
			continue;
		}
		// If a dialog is open, any nav event will close it
		if (gm.isDialogOpen()) { gm.closeDialog(); }
		// Let the current screen handle other events
		gm.getCurrentScreen()->manageEvent(event);
	}

	// Need to toggle full screen mode or adjust resolution?
	window.resize();
}

class DesktopHost final: public desktop::FrameHost {
	Game& gm;
	Window& window;
	Songs& songs;
	std::unique_lock<std::mutex> browserLock;

public:
	DesktopHost(Game& game, Songs& library): gm(game), window(game.window()), songs(library) {}
	bool finished() const noexcept override { return gm.isFinished(); }

	bool begin_frame() noexcept override {
		// Web requests also navigate the browser. The draw sees a single
		// selection, while swapping buffers and waiting leave it unlocked.
		browserLock = songs.lockBrowser();
		bool benchmarking = config["graphic/fps"].b();
		if (songs.takeLoadNotice()) {
			gm.dialog(fmt::format(_("Done Loading!\n Loaded {0} songs."), songs.loadedSongs()));
		}
		if (gm.runtime().take_screenshot()) {
			try {
				window.screenshot();
				gm.flashMessage(_("Screenshot taken!"));
			} catch (std::exception& e) {
				SpdLogger::error(LogSystem::IMAGE, "Screenshot failed, exception={}", e.what());
				gm.flashMessage(_("Screenshot failed!"));
			}
		}
		gm.updateScreen();  // Failed screen transitions are fatal.
		return benchmarking;
	}

	bool perform(desktop::FrameOp op, std::int64_t value) noexcept override {
		using desktop::FrameOp;
		try {
			switch (op) {
				case FrameOp::Draw:
					window.blank();
					window.render(gm, [this]{ gm.drawScreen(); });
					break;
				case FrameOp::Sync:
					glFinish();
					break;
				case FrameOp::Swap:
					browserLock.unlock();
					window.swap();
					break;
				case FrameOp::Prepare:
					updateTextures();
					browserLock.lock();
					gm.prepareScreen();
					browserLock.unlock();
					break;
				case FrameOp::ShowFps:
					gm.flashMessage(fmt::format("{} FPS", value));
					break;
				case FrameOp::WaitUntil:
					std::this_thread::sleep_until(Time(std::chrono::duration_cast<Clock::duration>(std::chrono::nanoseconds(value))));
					break;
				case FrameOp::Events: {
					browserLock.lock();
					auto eventTime = Clock::now();
					gm.controllers.process(eventTime);
					checkEvents(gm, eventTime);
					break;
				}
			}
			return true;
		} catch (std::runtime_error const& e) {
			SpdLogger::error(LogSystem::LOGGER, "Caught error, exception={}", e.what());
			gm.flashMessage(std::string("ERROR: ") + e.what());
			return false;
		}
	}

	void end_frame() noexcept override {
		if (browserLock.owns_lock()) browserLock.unlock();
	}

	void log_profile(rust::Str report) const noexcept override {
		SpdLogger::debug(LogSystem::PROFILER, std::string(report));
	}
};

void mainLoop(std::string const& songlist) {
	Window window{};
	SpdLogger::info(LogSystem::LOGGER, "Loading assets...");
	TranslationEngine localization;
	TextureLoader m_loader;
	Backgrounds backgrounds;
	Database database(PathCache::getConfigDir() / "database.xml");
	Songs songs(database, songlist);
	loadFonts();

	window.start();
	Game gm(window);

	auto& audio = gm.getAudio();

	// Load audio samples
	gm.loading(_("Loading audio samples..."), 0.5f);
	for (auto const& sample: desktop::samples())
		audio.loadSample(std::string(sample.name), findFile(std::string(sample.filename)));
	// Load screens
	gm.loading(_("Creating screens..."), 0.7f);
	gm.addScreen(std::make_unique<ScreenIntro>(gm, "Intro", audio));
	gm.addScreen(std::make_unique<ScreenSongs>(gm, "Songs", audio, songs, database));
	gm.addScreen(std::make_unique<ScreenSing>(gm, "Sing", audio, database, backgrounds));
	gm.addScreen(std::make_unique<ScreenPractice>(gm, "Practice", audio));
	gm.addScreen(std::make_unique<ScreenAudioDevices>(gm, "AudioDevices", audio));
	gm.addScreen(std::make_unique<ScreenPaths>(gm, "Paths", audio, songs));
	gm.addScreen(std::make_unique<ScreenPlayers>(gm, "Players", audio, database));
	gm.addScreen(std::make_unique<ScreenPlaylist>(gm, "Playlist", audio, songs, backgrounds));
	gm.activateScreen("Intro");
	gm.loading(_("Entering main menu..."), 0.8f);
	gm.updateScreen();  // exit/enter, any exception is fatal error
	gm.loading(_("Loading complete!"), 1.0f);
	WebServer server(gm, songs);
	DesktopHost host(gm, songs);
	auto start = desktop::steady_ticks();
	SpdLogger::info(LogSystem::LOGGER, "Assets loaded, entering main loop.");
	desktop::run_frames(host, start);

	auto browserLock = songs.lockBrowser();
	writeConfig(gm);
}

/// Simple test utility to make mapping of joystick buttons/axes easier
void jstestLoop() {
	try {
		config["graphic/fullscreen"].b() = false;
		config["graphic/window_width"].i() = 640;
		config["graphic/window_height"].i() = 360;
		
		Window window{};
		window.start();
		input::Controllers controllers;
		controllers.enableEvents(true);
		// Main loop
		cli::JoystickTest tester{};
		while (true) {
			SDL_Event e;
			while(SDL_PollEvent(&e) == 1) {
				rust::String ret;
				if (e.type == SDL_QUIT || (e.type == SDL_KEYDOWN && e.key.keysym.scancode == SDL_SCANCODE_ESCAPE)) {
					return;
				} else if (e.type == SDL_KEYDOWN) {
					auto key = e.key.keysym.scancode;
					auto name = SDL_GetScancodeName(key);
					ret = cli::keycode(static_cast<int>(key), name ? name : "", e.key.keysym.mod);
				} else if (e.type == SDL_JOYBUTTONDOWN) {
					ret = cli::button(e.jbutton.which, e.jbutton.button, e.jbutton.state);
				} else if (e.type == SDL_JOYAXISMOTION) {
					ret = tester.motion(e.jaxis.which, e.jaxis.axis, e.jaxis.value);
				} else if (e.type == SDL_JOYHATMOTION) {
					ret = cli::hat(e.jhat.which, e.jhat.hat, e.jhat.value);
				}
				if (!ret.empty()) std::cout << ret.c_str() << std::endl;
			}
			window.blank(); window.swap();
			std::this_thread::sleep_for(10ms); // Max 100 FPS
		}
	} catch (std::exception& e) {
		SpdLogger::error(LogSystem::CONTROLLERS, "Caught error, exception={}", e.what());
	}
	return;
}

static std::string argumentText(cli::Argument const& arg) {
	return {arg.bytes.begin(), arg.bytes.end()};
}

static void confOverride(rust::Vec<cli::Argument> const& values, std::string const& name) {
	if (values.empty()) return;
	auto& sl = config[name].sl();
	sl.clear();
	for (auto const& value: values) sl.emplace_back(argumentText(value));
}

void outputOptionalFeatureStatus();

// Fatal error handling: an error popup for users AND a full stack trace for developers.
//
// main() deliberately has no top-level try/catch. Catching an exception in main() means the
// stack has already been unwound by the time we get to handle it: every frame between the
// throw and main() is destroyed, so a debugger or core dump only shows main() and the
// original location of the error is lost; all that survives is the e.what() string.
//
// Instead, this function is installed with std::set_terminate(). When an exception is thrown
// and nothing catches it, the C++ runtime calls std::terminate() *at the throw site, without
// unwinding the stack* (exceptions are two-phase: the runtime first searches for a matching
// catch, and only unwinds once it has found one). So while this function runs, the frames
// of the code that threw are still on the stack, underneath this handler. That lets us:
//   1. get the exception message via std::current_exception() and log it,
//   2. show the user the usual "FATAL ERROR, please report this" popup, and then
//   3. call std::abort(). That raises SIGABRT with the original stack still in place, so
//      gdb stops right there (`bt` shows the throwing function), a core dump has the full
//      backtrace, and on Windows the crash dump / JIT debugger sees the real crash site.
//
// This also covers fatal errors that a try/catch in main() never could: exceptions escaping
// from other threads (songs loader, backgrounds, webcam, webserver...), exceptions thrown
// through noexcept functions, and std::terminate() called directly.
//
// Exceptions that the game can recover from must still be caught where they happen (see the
// per-frame catch in mainLoop()). Note that a try/catch in between, even one that rethrows
// with `throw;`, unwinds the stack up to that point, so this only preserves the stack for
// exceptions that nothing catches.
[[noreturn]] static void fatalErrorHandler() {
	// Guard against recursion (if anything below throws, std::terminate() is called again on
	// this thread) and against several threads failing at once (the others wait here until
	// the first one aborts the process, so only one popup is shown).
	static std::mutex fatalErrorMutex;
	thread_local bool insideHandler = false;
	if (insideHandler) std::abort();
	insideHandler = true;
	std::lock_guard<std::mutex> lock(fatalErrorMutex);

	// Rethrowing and catching here only handles a copy of the exception inside this handler.
	// The stack frames of the original throw are left as they are.
	std::string msg = "std::terminate() was called without an active exception.";
	if (std::exception_ptr eptr = std::current_exception()) {
		try {
			std::rethrow_exception(eptr);
		} catch (std::exception const& e) {
			msg = e.what();
		} catch (...) {
			msg = "Unknown exception (not derived from std::exception).";
		}
	}

	// Log first, and flush, before showing the popup: the popup blocks until the user closes
	// it, and std::abort() skips destructors (including ~SpdLogger, which would normally flush
	// the asynchronous logger), so without this the log could miss the very error it is about.
	if (SpdLogger::initialized()) {
		SpdLogger::error(LogSystem::LOGGER, "Fatal error, exception={}", msg);
		SpdLogger::notice(LogSystem::LOGGER, "More details might be available in {}", PathCache::getLogFilename().u8string());
		// The loggers are asynchronous: flush() only queues a flush request behind the pending
		// messages, and shutdown() waits for that queue to be processed. Both are needed: the
		// Rust file sink is buffered and std::abort() skips destructors.
		spdlog::default_logger()->flush();
		spdlog::shutdown();
	} else {
		std::cerr << "FATAL ERROR: " << msg << std::endl;
	}

	auto errorMsg = fmt::format(
	"{}"
	"\nIf you think this is a bug in Performous, please report it at \n"
	"  https://github.com/performous/performous/issues"
	, msg);
	SDL_ShowSimpleMessageBox(SDL_MESSAGEBOX_ERROR, "FATAL ERROR", errorMsg.c_str(), nullptr);

	std::abort(); // Not exit(): abort keeps the stack intact for the debugger / core dump.
}

int main(int argc, char** argv) {
	// Installed first so that it covers everything below. See fatalErrorHandler() for why we
	// use this instead of wrapping main() in a try/catch.
	std::set_terminate(fatalErrorHandler);
#if BOOST_OS_WINDOWS
	// Establish the CRT descriptors before the logger redirects stderr.
	Platform platform;
#endif
	std::srand(static_cast<unsigned>(std::time(nullptr)));
	// Use the arguments delivered by SDL, including non-UTF-8 paths on Unix.
	rust::Vec<cli::Argument> args;
	for (int i = 1; i < argc; ++i) {
		auto bytes = reinterpret_cast<std::uint8_t const*>(argv[i]);
		args.push_back(cli::argument({bytes, std::strlen(argv[i])}));
	}
	auto options = cli::parse(std::move(args));
	if (!options.diagnostic.empty())
		std::cerr.write(reinterpret_cast<char const*>(options.diagnostic.data()), static_cast<std::streamsize>(options.diagnostic.size()));
	if (options.failed) return EXIT_FAILURE;
	if (options.version) {
		std::cout << PACKAGE " " VERSION << std::endl;
		return EXIT_SUCCESS;
	}
	if (options.help) {
		std::cout << std::string(cli::usage()) << std::flush;
		return EXIT_SUCCESS;
	}
	auto levelString = UnicodeUtil::toUpper(argumentText(options.log));
	auto levelEnum = spdlog::level::from_str(levelString);
	
	if (levelString != "OFF" && levelEnum == spdlog::level::off) {
		// spdlog::level::off is the default fallback for level::from_str, so only take that value into account if it was explicitly requested.
		levelEnum = spdlog::level::warn; // The default warn is our notice.
	}	
	// Configuration queries the host APIs. Keep PortAudio alive until after
	// the game shuts down, but handle unavailable audio before creating it.
	std::optional<portaudio::Init> audioSystem;
	try {
		audioSystem.emplace();
	} catch (portaudio::Error const& e) {
		std::cerr << e.what() << " (" << e.code() << ')' << std::endl;
		return EXIT_FAILURE;
	}
	PathCache::pathBootstrap();
	SpdLogger spdLogger(levelEnum);
#if !BOOST_OS_WINDOWS
	Platform platform;
#endif
	// No try/catch here on purpose: uncaught exceptions go to fatalErrorHandler().
	outputOptionalFeatureStatus();

	readConfig();
	SpdLogger::toggleProfilerLogger();

	if (options.audiohelp) {
		SpdLogger::notice(LogSystem::LOGGER, "Starting the audio subsystem for audiohelp (errors printed on console may be ignored).");
		Audio audio;
		// Print the devices
		std::cout << portaudio::AudioBackends().dump();
		std::cout << std::string(cli::audio_usage()) << std::flush;
		return EXIT_SUCCESS;
	}
	// Override XML config for options that were specified from commandline or performous.conf
	confOverride(options.folders, "paths/songs");
	confOverride(options.devices, "audio/devices");
	if (options.jstest) { // Joystick test program
		SpdLogger::info(LogSystem::CONTROLLERS, 
			"Starting jstest input test utility.\n"
			"Joystick utility - Touch your joystick to see buttons here\n"
			"Hit ESC (window focused) to quit"
		);
		jstestLoop();
		SpdLogger::info(LogSystem::LOGGER, "Exiting normally.");
		return EXIT_SUCCESS;
	}
	// Run the game init and main loop
	mainLoop(argumentText(options.songlist));
	SpdLogger::info(LogSystem::LOGGER, "Exiting normally.");
	return EXIT_SUCCESS; // Do not remove. SDL_Main (which this function is called on some platforms) needs return statement.
}

void outputOptionalFeatureStatus() {
	SpdLogger::notice(LogSystem::LOGGER,
		fmt::runtime(
			"{0} {1} starting...\n"
			"{5}Internationalization:     Enabled.\n"
			"{5}MIDI Hardware I/O:        {2}.\n"
			"{5}Webcam support:           {3}.\n"
			"{5}Webserver support:        {4}.\n"
		),
		PACKAGE,
		VERSION,
		input::Hardware::midiEnabled() ? "Enabled" : "Disabled",
		Webcam::enabled() ? "Enabled" : "Disabled",
		WebServer::enabled() ? "Enabled" : "Disabled",
		SpdLogger::newLineDec
	);
}
