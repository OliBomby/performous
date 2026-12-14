#include "log.hh"

#include "configuration.hh"
#include "assets.hh"
#include "platform.hh"
#include "performous-core/src/logging.rs.h"
#include "util.hh"

#include <boost/iostreams/device/file_descriptor.hpp>
#include <boost/iostreams/stream.hpp>
#include <chrono>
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

using IOStream = boost::iostreams::stream<boost::iostreams::file_descriptor_sink>;

// Capture stderr spam from other libraries and log it properly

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
}

struct StderrGrabber {
	IOStream stream;
	std::streambuf* backup;
	std::optional<rust::Box<logging::Capture>> logger;
	int handle_fd = -1;
	StderrGrabber(): backup(std::cerr.rdbuf()) {
		if (Platform::stderr_fd < 0) return;
		handle_fd = dup(Platform::stderr_fd);
		if (handle_fd < 0) return;
#if BOOST_OS_WINDOWS
		stream.open(boost::iostreams::file_descriptor_sink(reinterpret_cast<HANDLE>(_get_osfhandle(handle_fd)), boost::iostreams::never_close_handle));
#else
		stream.open(boost::iostreams::file_descriptor_sink(handle_fd, boost::iostreams::never_close_handle));
#endif
		try {
			logger.emplace(logging::capture());
		} catch (rust::Error const& e) {
			SpdLogger::notice(LogSystem::STDERR, "`pipe` returned an error: {}", e.what());
			return;
		}
		if (!connectStderr((*logger)->endpoint())) {
			logger.reset();
			return;
		}
		(*logger)->connected();
		std::cerr.rdbuf(stream.rdbuf());
		SpdLogger::info(LogSystem::STDERR, "Standard error output redirected here.");
	}
	~StderrGrabber() {
		if (handle_fd < 0) return;
		if (logger) {
			std::cerr.rdbuf(backup);
			dup2(handle_fd, Platform::stderr_fd); // Closing the pipe releases the reader.
		}
		stream.close();
		close(handle_fd);
	}
};

std::unique_ptr<StderrGrabber> SpdLogger::grabber;

SpdLogger::SpdLogger(LogLevel consoleLevel) {
	auto time = std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch());
	logging::start(assets::bytes(PathCache::getLogFilename().u8string()),
		assets::bytes(PathCache::getProfilerLogFilename().u8string()),
		PACKAGE, VERSION, timeFormat(time, "%Y/%m/%d @ %H:%M:%S"), consoleLevel);
	grabber = std::make_unique<StderrGrabber>();
	std::atexit(onExit);
}

void SpdLogger::toggleProfilerLogger() {
	switch (logging::profile(config["graphic/fps"].b())) {
		case logging::ProfileAction::Start:
			notice(LogSystem::LOGGER, "Starting profiler... saving log at={}", PathCache::getProfilerLogFilename());
			break;
		case logging::ProfileAction::Stop:
			notice(LogSystem::LOGGER, "Stopping profiler...");
			break;
		case logging::ProfileAction::Unavailable: break;
	}
}

SpdLogger::~SpdLogger() {
	grabber.reset();
	finish();
}

void SpdLogger::onExit() {
	if (!grabber) return;  // Normal end: ~SpdLogger has run
	// A library called exit() while Performous runs, so other threads are still running too. Log what the
	// library printed (the reason) and say what happened, then end without destroying the statics under them.
	grabber.reset();  // Logs the rest of stderr
	error(LogSystem::STDERR, "A library ended Performous, see the messages above.");
	finish();
	std::_Exit(EXIT_FAILURE);
}

void SpdLogger::finish() {
	if (logging::writing_file()) notice(LogSystem::LOGGER, "More details might be available in {}", PathCache::getLogFilename().u8string());
	logging::stop();
}

void SpdLogger::vlog(LogSystem subsystem, LogLevel level, fmt::string_view format, fmt::format_args args) {
	logging::record(subsystem, level, assets::bytes(fmt::vformat(format, args)));
}
