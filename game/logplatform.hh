#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <ctime>

namespace logging {
	// Use the same timezone and daylight saving rules as the desktop.
	inline void local_clock(std::int64_t seconds, rust::Slice<std::uint8_t> text) noexcept {
		std::time_t when = static_cast<std::time_t>(seconds);
		std::tm local{};
#ifdef _WIN32
		if (localtime_s(&local, &when) != 0) return;
#else
		if (!localtime_r(&when, &local)) return;
#endif
		if (text.size() >= 20)
			std::strftime(reinterpret_cast<char*>(text.data()), text.size(), "%Y-%m-%d %H:%M:%S", &local);
	}
}

#ifdef _WIN32
namespace logging {
	void windows_console(bool error, std::uint16_t color, rust::Slice<std::uint8_t const> line, std::size_t begin, std::size_t end) noexcept;
}
#endif
