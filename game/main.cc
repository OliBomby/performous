#define SDL_MAIN_HANDLED
#include "assets.hh"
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
#include "performous-core/src/cli/desktop.rs.h"
#include <boost/predef/os/windows.h>
#include <fmt/format.h>
#include <SDL_main.h>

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
	std::optional<rust::Box<library::BrowserGuard>> browserLock;
	std::int64_t eventTime{};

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
		gm.getAudio().load_effect(name, assets::bytes(findFile(std::string(file)).u8string()));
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
					browserLock.reset();
					window.swap();
					break;
				case FrameOp::Prepare:
					updateTextures();
					browserLock = songs.lockBrowser();
					gm.prepareScreen();
					browserLock.reset();
					break;
				case FrameOp::ShowFps:
					gm.flashMessage(fmt::format("{} FPS", value));
					break;
				case FrameOp::WaitUntil:
					std::this_thread::sleep_until(Time(std::chrono::duration_cast<Clock::duration>(std::chrono::nanoseconds(value))));
					break;
				case FrameOp::Events: {
					browserLock = songs.lockBrowser();
					eventTime = std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch()).count();
					gm.controllers->poll(eventTime);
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
		return window.pollInput(*gm.controllers, eventTime, keysOnly);
	}

	void forward(desktop::ScreenInput const& input) override { gm.getCurrentScreen()->screenInput(input); }
	void fullscreen() override {
		auto& enabled = config["graphic/fullscreen"];
		enabled.set_flag(!enabled.b());
	}
	input::Router& router() noexcept override { return gm.controllers->router(); }
	input::Modes keyboard_modes() const override {
		return {true, config["game/keyboard_guitar"].b(), config["game/keyboard_keytar"].b(),
			config["game/keyboard_drumkit"].b(), config["game/keyboard_dancepad"].b()};
	}
	void adjust_volume(desktop::Volume volume) override {
		auto& item = config[volume.music ? "audio/music_volume" : "audio/preview_volume"];
		item.change(volume.direction > 0 ? 1 : -1);
		gm.flashMessage(std::string(item.short_desc) + ": " + displayValue(item));
	}
	void navigate(input::Action const& action) override {
		gm.closeDialog();
		gm.getCurrentScreen()->manageEvent(action);
	}
	void resize() override { window.resize(); }

	void end_frame() noexcept override {
		browserLock.reset();
	}

	void log_profile(rust::Str report) const noexcept override {
		SpdLogger::debug(LogSystem::PROFILER, std::string(report));
	}
};

class JoystickWindow final : public cli::TestWindow {
	Window window;
	std::optional<rust::Box<input::ControllerState>> controllers;
public:
	JoystickWindow() {
		window.start();
		controllers.emplace(input::openControllers());
		(*controllers)->router().enable_devices(true);
	}

	cli::TestEvent poll() override { return window.pollTest(); }

	void refresh() override {
		window.blank();
		window.swap();
	}
};

// Keep std::terminate at the original throw site. A catch in main would
// unwind the frames needed by a debugger and miss other threads entirely.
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

	desktop_sdl::report_fatal(assets::bytes(msg));
	std::abort(); // Not exit(): abort keeps the stack intact for the debugger / core dump.
}

// Device enumeration during configuration needs PortAudio. Keep the native
// objects alive through the final game callback, then release them in reverse
// order. On Windows the console already exists when logging starts.
class NativeApplication final : public cli::Application {
#if BOOST_OS_WINDOWS
	Platform console;
#endif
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
		return {input::midiEnabled, Webcam::enabled(), WebServer::enabled()};
	}

	void configure() noexcept override {
		readConfig();
		SpdLogger::toggleProfilerLogger();
	}

	void audio_help(rust::Str usage) noexcept override {
		auto audio = openAudio();
		std::cout << std::string(devices::discover_report(portaudio::apis())) << std::string(usage) << std::flush;
	}

	void override_list(rust::Str name, rust::Slice<cli::Argument const> values) noexcept override {
		auto& list = stringList(config[std::string(name)]);
		list.text.clear();
		list.text.reserve(values.size());
		for (auto const& value: values) list.append({value.bytes.data(), value.bytes.size()});
	}

	std::unique_ptr<cli::TestWindow> joystick_test() override {
		config["graphic/fullscreen"].set_flag(false);
		config["graphic/window_width"].set_integer(640);
		config["graphic/window_height"].set_integer(360);
		return std::make_unique<JoystickWindow>();
	}
	std::unique_ptr<desktop::FrameHost> open_game(rust::Slice<std::uint8_t const> songlist) noexcept override {
		return std::make_unique<DesktopHost>(text(songlist));
	}
};

std::unique_ptr<cli::Application> cli::start_desktop(cli::Build& build) noexcept {
	std::set_terminate(fatalErrorHandler);
	SDL_SetMainReady();
	auto app = std::make_unique<NativeApplication>();
	std::srand(static_cast<unsigned>(std::time(nullptr)));
	build.package = PACKAGE;
	build.version = VERSION;
	return app;
}
