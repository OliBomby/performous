#pragma once

#include "rust/cxx.h"
#include "framehost.hh"
#include <cstdint>
#include <memory>

namespace logging { enum class Level: std::uint8_t; }
namespace settings { struct Control; }

namespace cli {
	struct Build;
	struct Application;
	std::unique_ptr<Application> start_desktop(Build&) noexcept;
	struct AudioInit;
	struct AudioHelp;
	struct Features;
	struct TestEvent;

	struct TestWindow {
		virtual ~TestWindow() = default;
		virtual TestEvent poll() = 0;
		virtual void refresh() = 0;
	};

	// All calls stay on the SDL main thread. An unhandled platform error
	// still reaches the game's fatal error handler at its original site.
	struct Application {
		virtual ~Application() = default;
		virtual void print(bool error, rust::Slice<std::uint8_t const> bytes) noexcept = 0;
		virtual rust::String upper_level(rust::Slice<std::uint8_t const> level) noexcept = 0;
		virtual AudioInit initialize_audio() noexcept = 0;
		virtual void bootstrap_paths() noexcept = 0;
		virtual void start_logging(logging::Level level) noexcept = 0;
		virtual void finish_platform() noexcept = 0;
		virtual Features features() const noexcept = 0;
		virtual void configure() noexcept = 0;
		virtual AudioHelp audio_help() noexcept = 0;
		virtual settings::Control& list(rust::Str name) noexcept = 0;
		virtual settings::Item& setting(rust::Str name) = 0;
		virtual std::unique_ptr<TestWindow> joystick_test() = 0;
		virtual std::unique_ptr<desktop::FrameHost> open_game(rust::Slice<std::uint8_t const> songlist) noexcept = 0;
	};
}
