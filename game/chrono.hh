#pragma once

#include <chrono>

using namespace std::literals::chrono_literals;
using Clock = std::chrono::steady_clock;
using Time = Clock::time_point;
using Seconds = std::chrono::duration<double>;

static inline Clock::duration clockDur(Seconds d) {
	return std::chrono::duration_cast<Clock::duration>(d);
}

#include <cstdint>

namespace animclock {
	inline Time realNow() { return Clock::now(); }
	/// Time source for Rust game animations. Tests replace it to make animations (and gameplay that
	/// depends on them, e.g. correctness or GodMode) deterministic.
	inline Time (*now)() = &realNow;
	inline std::int64_t ticks() noexcept {
		return std::chrono::duration_cast<std::chrono::nanoseconds>(now().time_since_epoch()).count();
	}
}

#include <cstdlib>

namespace playback {
	// Keep the shared random sequence and platform RAND_MAX during the port.
	inline double dither(double length) noexcept {
		return length * 0.1 * std::rand() / RAND_MAX;
	}
}
