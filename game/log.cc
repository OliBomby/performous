#include "log.hh"

#include "configuration.hh"
#include "assets.hh"
#include "platform.hh"
#include "performous-core/src/logging.rs.h"

#include <cerrno>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <optional>

#if defined(__unix__) || defined(__APPLE__)
#include <unistd.h>
#elif (BOOST_OS_WINDOWS)
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#include <cstdio>

#if defined(_MSC_VER)
#pragma warning(disable : 4996)
#endif

#endif

namespace {
	bool connectStderr(std::uintptr_t endpoint) {
#if BOOST_OS_WINDOWS
		// Rust lends its writer. The CRT takes ownership of a different
		// handle and closes it after duplicating it into the stderr slot.
		auto process = GetCurrentProcess();
		HANDLE copy = nullptr;
		if (!DuplicateHandle(process, reinterpret_cast<HANDLE>(endpoint), process, &copy, 0, FALSE, DUPLICATE_SAME_ACCESS))
			return false;
		int fd = _open_osfhandle(reinterpret_cast<std::intptr_t>(copy), _O_BINARY | _O_WRONLY);
		if (fd < 0) {
			CloseHandle(copy);
			return false;
		}
		bool installed = _dup2(fd, Platform::stderr_fd) == 0;
		_close(fd);
		return installed;
#else
		return dup2(static_cast<int>(endpoint), Platform::stderr_fd) >= 0;
#endif
	}

	// Keep C++ diagnostics on the original console while native libraries
	// write into the pipe. Only the CRT may replace its stderr descriptor.
	class Console final: public logging::NativeStderr, private std::streambuf {
		int saved = -1;
		std::streambuf* previous = nullptr;

		std::streamsize xsputn(char const* data, std::streamsize size) override {
			std::streamsize done = 0;
			while (done < size) {
#if BOOST_OS_WINDOWS
				DWORD count = 0;
				auto handle = reinterpret_cast<HANDLE>(_get_osfhandle(saved));
				if (!WriteFile(handle, data + done, static_cast<DWORD>(size - done), &count, nullptr) || !count) break;
#else
				auto count = write(saved, data + done, static_cast<std::size_t>(size - done));
				if (count < 0 && errno == EINTR) continue;
				if (count <= 0) break;
#endif
				done += count;
			}
			return done;
		}

		int_type overflow(int_type value) override {
			if (traits_type::eq_int_type(value, traits_type::eof())) return traits_type::not_eof(value);
			char byte = traits_type::to_char_type(value);
			return xsputn(&byte, 1) == 1 ? value : traits_type::eof();
		}

	public:
		bool install(logging::StderrPipe const& pipe) noexcept override {
			saved = dup(Platform::stderr_fd);
			if (saved < 0 || !connectStderr(pipe.endpoint())) return false;
			previous = std::cerr.rdbuf(this);
			return true;
		}
		~Console() override {
			if (previous) {
				std::cerr.rdbuf(previous);
				dup2(saved, Platform::stderr_fd);
			}
			if (saved >= 0) close(saved);
		}
	};

	std::optional<rust::Box<logging::DesktopLog>> desktopLog;

	void stopLogging(bool unexpected) {
		auto log = std::move(*desktopLog);
		desktopLog.reset();
		logging::end_desktop(std::move(log), unexpected);
	}
}

SpdLogger::SpdLogger(LogLevel consoleLevel) {
	std::unique_ptr<logging::NativeStderr> sink;
	if (Platform::stderr_fd >= 0) sink = std::make_unique<Console>();
	desktopLog.emplace(logging::start_desktop(PACKAGE, VERSION, consoleLevel, std::move(sink)));
	std::atexit(onExit);
}

void SpdLogger::toggleProfilerLogger() {
	logging::toggle_profile(config["graphic/fps"].b());
}

SpdLogger::~SpdLogger() {
	stopLogging(false);
}

void SpdLogger::onExit() {
	if (!desktopLog) return;
	// A library called exit() with other threads still running. Avoid
	// destroying statics under them after flushing the final messages.
	stopLogging(true);
	std::_Exit(EXIT_FAILURE);
}

void SpdLogger::vlog(LogSystem subsystem, LogLevel level, fmt::string_view format, fmt::format_args args) {
	logging::record(subsystem, level, assets::bytes(fmt::vformat(format, args)));
}
