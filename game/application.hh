#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace cli {
	struct Argument;
	struct Features;

	// All calls stay on the SDL main thread. An unhandled platform error
	// still reaches the game's fatal error handler at its original site.
	struct Application {
		virtual ~Application() = default;
		virtual void print(bool error, rust::Slice<std::uint8_t const> bytes) noexcept = 0;
		virtual bool initialize(rust::Slice<std::uint8_t const> level) noexcept = 0;
		virtual Features features() const noexcept = 0;
		virtual void configure() noexcept = 0;
		virtual void audio_help(rust::Str usage) noexcept = 0;
		virtual void override_list(rust::Str name, rust::Slice<Argument const> values) noexcept = 0;
		virtual void joystick_test() noexcept = 0;
		virtual void play(rust::Slice<std::uint8_t const> songlist) noexcept = 0;
	};
}
