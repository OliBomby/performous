#include "logplatform.hh"

#ifdef _WIN32
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
namespace logging {
	void windows_console(bool error, std::uint16_t color, rust::Slice<std::uint8_t const> line, std::size_t begin, std::size_t end) noexcept {
		HANDLE output = GetStdHandle(error ? STD_ERROR_HANDLE : STD_OUTPUT_HANDLE);
		if (!output || output == INVALID_HANDLE_VALUE || begin > end || end > line.size()) return;
		DWORD written = 0;
		CONSOLE_SCREEN_BUFFER_INFO info{};
		if (!GetConsoleScreenBufferInfo(output, &info)) {
			WriteFile(output, line.data(), static_cast<DWORD>(line.size()), &written, nullptr);
			return;
		}
		auto print = [&](std::size_t from, std::size_t to) {
			if (to > from) WriteConsoleA(output, line.data() + from, static_cast<DWORD>(to - from), &written, nullptr);
		};
		print(0, begin);
		SetConsoleTextAttribute(output, (info.wAttributes & 0xfff0) | color);
		print(begin, end);
		SetConsoleTextAttribute(output, info.wAttributes);
		print(end, line.size());
	}
}
#endif
