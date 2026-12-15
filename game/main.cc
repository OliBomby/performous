#include "backgrounds.hh"
#include "game.hh"
#include "chrono.hh"
#include "config.hh"
#include "controllers.hh"
#include "database.hh"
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

class DesktopHost final: public desktop::FrameHost {
	// The Rust launcher owns one of these for the session. Declaration
	// order keeps all resources used by screen destructors alive.
	Window window;
	TranslationEngine localization;
	TextureLoader loader;
	Backgrounds backgrounds;
	Database database{PathCache::getConfigDir() / "database.xml"};
	Songs songs;
	Game gm;
	std::optional<WebServer> server;
	std::unique_lock<std::mutex> browserLock;
	Time eventTime{};

	static TranslationEngine startLocale() {
		SpdLogger::info(LogSystem::LOGGER, "Loading assets...");
		return TranslationEngine{};
	}
	Window& startWindow() {
		loadFonts();
		window.start();
		return window;
	}

public:
	explicit DesktopHost(std::string const& songlist):
	  localization(startLocale()), songs(database, songlist), gm(startWindow()) {}

	void loading(desktop::LoadStep step, float progress) noexcept override {
		using desktop::LoadStep;
		switch (step) {
			case LoadStep::Samples: gm.loading(_("Loading audio samples..."), progress); break;
			case LoadStep::Screens: gm.loading(_("Creating screens..."), progress); break;
			case LoadStep::Enter: gm.loading(_("Entering main menu..."), progress); break;
			case LoadStep::Complete: gm.loading(_("Loading complete!"), progress); break;
		}
	}

	void load_sample(rust::Str name, rust::Str file) noexcept override {
		gm.getAudio().loadSample(std::string(name), findFile(std::string(file)));
	}

	std::unique_ptr<Screen> make_screen(desktop::ScreenKind kind) noexcept override {
		using Kind = desktop::ScreenKind;
		auto& audio = gm.getAudio();
		switch (kind) {
			case Kind::Intro: return std::make_unique<ScreenIntro>(gm, audio);
			case Kind::Songs: return std::make_unique<ScreenSongs>(gm, audio, songs, database);
			case Kind::Sing: return std::make_unique<ScreenSing>(gm, audio, database, backgrounds);
			case Kind::Practice: return std::make_unique<ScreenPractice>(gm, audio);
			case Kind::AudioDevices: return std::make_unique<ScreenAudioDevices>(gm, audio);
			case Kind::Paths: return std::make_unique<ScreenPaths>(gm, audio, songs);
			case Kind::Players: return std::make_unique<ScreenPlayers>(gm, audio, database);
			case Kind::Playlist: return std::make_unique<ScreenPlaylist>(gm, audio, songs, backgrounds);
		}
		std::terminate();
	}

	void leave_screen(std::size_t index) noexcept override { gm.runtime().screen(index)->exit(); }
	void enter_screen(std::size_t index) noexcept override { gm.runtime().screen(index)->enter(); }
	void screenshot() override { window.screenshot(); }
	void screenshot_notice(bool saved) noexcept override {
		gm.flashMessage(saved ? _("Screenshot taken!") : _("Screenshot failed!"));
	}
	void ready() noexcept override { server.emplace(gm, songs); }
	void save() noexcept override {
		auto lock = songs.lockBrowser();
		writeConfig(gm);
	}

	bool finished() const noexcept override { return gm.isFinished(); }

	bool begin_frame() noexcept override {
		// Web requests also navigate the browser. The draw sees a single
		// selection, while swapping buffers and waiting leave it unlocked.
		browserLock = songs.lockBrowser();
		bool benchmarking = config["graphic/fps"].b();
		if (songs.takeLoadNotice()) {
			gm.dialog(fmt::format(_("Done Loading!\n Loaded {0} songs."), songs.loadedSongs()));
		}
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
					eventTime = Clock::now();
					gm.controllers.process(eventTime);
					break;
				}
			}
			return true;
		} catch (std::runtime_error const& e) {
			frame_error(e.what());
			return false;
		}
	}

	void frame_error(rust::Str message) noexcept override {
		SpdLogger::error(LogSystem::LOGGER, "Caught error, exception={}", std::string(message));
		gm.flashMessage("ERROR: " + std::string(message));
	}

	desktop::Desktop& runtime() noexcept override { return gm.runtime(); }

	desktop::PlatformInput poll_input(bool keysOnly) override {
		static_assert(SDL_QUIT == 0x100 && SDL_KEYDOWN == 0x300 && SDL_KEYUP == 0x301 && SDL_TEXTINPUT == 0x303);
		static_assert(SDL_SCANCODE_BACKSPACE == 42 && KMOD_ALT == 0x300 && KMOD_SHIFT == 3);
		SDL_Event event;
		while (true) {
			if (SDL_PollEvent(&event) != 1) return {};
			if (event.type == SDL_KEYDOWN || event.type == SDL_KEYUP) break;
			if (event.type >= SDL_JOYAXISMOTION && event.type <= SDL_JOYBUTTONUP)
				gm.controllers.joystick(input::joystickEvent(event), eventTime);
			if (event.type == SDL_WINDOWEVENT)
				window.event(event.window.event, event.window.data1, event.window.data2);
			if (!keysOnly || event.type == SDL_QUIT) break;
		}
		desktop::PlatformInput input{};
		input.present = true;
		input.kind = event.type;
		if (event.type == SDL_KEYDOWN || event.type == SDL_KEYUP) {
			input.time = std::chrono::duration_cast<std::chrono::nanoseconds>(eventTime.time_since_epoch()).count();
			input.code = event.key.keysym.scancode;
			input.modifiers = event.key.keysym.mod;
			input.shortcut = Platform::defaults().modifier;
		} else if (event.type == SDL_TEXTINPUT) {
			static_assert(sizeof(event.text.text) == sizeof(input.text));
			for (std::size_t i = 0; i < input.text.size() && event.text.text[i]; ++i)
				input.text[i] = static_cast<std::uint8_t>(event.text.text[i]);
		}
		return input;
	}

	void forward(desktop::ScreenInput const& input) override { gm.getCurrentScreen()->screenInput(input); }
	void fullscreen() override {
		auto& enabled = config["graphic/fullscreen"].b();
		enabled = !enabled;
	}
	input::Router& router() noexcept override { return gm.controllers.router(); }
	input::Modes keyboard_modes() const override {
		return {true, config["game/keyboard_guitar"].b(), config["game/keyboard_keytar"].b(),
			config["game/keyboard_drumkit"].b(), config["game/keyboard_dancepad"].b()};
	}
	void adjust_volume(desktop::Volume volume) override {
		auto& item = config[volume.music ? "audio/music_volume" : "audio/preview_volume"];
		if (volume.direction > 0) ++item; else --item;
		gm.flashMessage(item.getShortDesc() + ": " + item.getValue());
	}
	void navigate(input::Action const& action) override {
		gm.closeDialog();
		gm.getCurrentScreen()->manageEvent(action);
	}
	void resize() override { window.resize(); }

	void end_frame() noexcept override {
		if (browserLock.owns_lock()) browserLock.unlock();
	}

	void log_profile(rust::Str report) const noexcept override {
		SpdLogger::debug(LogSystem::PROFILER, std::string(report));
	}
};

class JoystickWindow final : public cli::TestWindow {
	Window window;
	std::optional<input::Controllers> controllers;
public:
	JoystickWindow() {
		window.start();
		controllers.emplace();
		controllers->enableEvents(true);
	}

	cli::TestEvent poll() override {
		static_assert(SDL_SCANCODE_ESCAPE == 41);
		SDL_Event event;
		cli::TestEvent result{};
		if (SDL_PollEvent(&event) != 1) return result;
		if (event.type == SDL_QUIT) {
			result.kind = cli::TestKind::Close;
		} else if (event.type == SDL_KEYDOWN) {
			auto const& key = event.key.keysym;
			result.kind = cli::TestKind::Key;
			result.code = key.scancode;
			result.mods = key.mod;
			if (auto name = SDL_GetScancodeName(key.scancode)) result.label = name;
		} else {
			result.kind = cli::TestKind::Joystick;
			result.joystick = input::joystickEvent(event);
		}
		return result;
	}

	void refresh() override {
		window.blank();
		window.swap();
	}
};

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
// per-frame catch in DesktopHost). Note that a try/catch in between, even one that rethrows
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
		// Join the worker before abort skips the buffered file destructors.
		logging::stop();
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

// Device enumeration during configuration needs PortAudio. Keep the native
// objects alive through the final game callback, then release them in reverse
// order. On Windows the console already exists when logging starts.
class NativeApplication final : public cli::Application {
	std::optional<portaudio::Init> audioSystem;
	std::optional<SpdLogger> logger;
#if !BOOST_OS_WINDOWS
	std::optional<Platform> platform;
#endif

	static std::string text(rust::Slice<std::uint8_t const> bytes) {
		return {bytes.begin(), bytes.end()};
	}

public:
	void print(bool error, rust::Slice<std::uint8_t const> bytes) noexcept override {
		auto& out = error ? std::cerr : std::cout;
		out.write(reinterpret_cast<char const*>(bytes.data()), static_cast<std::streamsize>(bytes.size()));
		out.flush();
	}

	bool initialize(rust::Slice<std::uint8_t const> level) noexcept override {
		auto consoleLevel = logging::level(UnicodeUtil::toUpper(text(level)));
		try {
			audioSystem.emplace();
		} catch (portaudio::Error const& e) {
			std::cerr << e.what() << " (" << e.code() << ')' << std::endl;
			return false;
		}
		PathCache::pathBootstrap();
		logger.emplace(consoleLevel);
#if !BOOST_OS_WINDOWS
		platform.emplace();
#endif
		return true;
	}

	cli::Features features() const noexcept override {
		return {input::Hardware::midiEnabled(), Webcam::enabled(), WebServer::enabled()};
	}

	void configure() noexcept override {
		readConfig();
		SpdLogger::toggleProfilerLogger();
	}

	void audio_help(rust::Str usage) noexcept override {
		Audio audio;
		std::cout << portaudio::backendReport() << std::string(usage) << std::flush;
	}

	void override_list(rust::Str name, rust::Slice<cli::Argument const> values) noexcept override {
		auto& list = config[std::string(name)].listControl();
		list.text.clear();
		list.text.reserve(values.size());
		for (auto const& value: values) list.append({value.bytes.data(), value.bytes.size()});
	}

	std::unique_ptr<cli::TestWindow> joystick_test() override {
		config["graphic/fullscreen"].b() = false;
		config["graphic/window_width"].i() = 640;
		config["graphic/window_height"].i() = 360;
		return std::make_unique<JoystickWindow>();
	}
	std::unique_ptr<desktop::FrameHost> open_game(rust::Slice<std::uint8_t const> songlist) noexcept override {
		return std::make_unique<DesktopHost>(text(songlist));
	}
};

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
	NativeApplication app;
	return cli::launch(app, std::move(args), PACKAGE, VERSION) ? EXIT_SUCCESS : EXIT_FAILURE;
}
