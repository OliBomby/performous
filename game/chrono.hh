#pragma once

#include <chrono>
#include <cstdint>

using namespace std::literals::chrono_literals;
using Clock = std::chrono::steady_clock;
using Time = Clock::time_point;

namespace animclock {
	inline Time realNow() { return Clock::now(); }
	/// Time source for Rust game animations. Tests replace it to make animations (and gameplay that
	/// depends on them, e.g. correctness or GodMode) deterministic.
	inline Time (*now)() = &realNow;
	inline std::int64_t ticks() noexcept {
		return std::chrono::duration_cast<std::chrono::nanoseconds>(now().time_since_epoch()).count();
	}
}
