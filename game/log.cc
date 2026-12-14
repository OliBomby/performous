#include "log.hh"

#include "configuration.hh"
#include "assets.hh"
#include "platform.hh"
#include "performous-core/src/logging.rs.h"
#include "util.hh"

#include <boost/iostreams/device/file_descriptor.hpp>
#include <boost/iostreams/stream.hpp>
#include <array>
#include <cerrno>
#include <chrono>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <future>
#include <iostream>
#include <string_view>

#if defined(__unix__) || defined(__APPLE__)
#include <unistd.h>
#elif (BOOST_OS_WINDOWS)
#include <errhandlingapi.h>
#include <fcntl.h>
#include <fileapi.h>
#include <io.h>
#include <processenv.h>
#include <cstdio>

#if defined(_MSC_VER)
#pragma warning(disable : 4996)
#endif

#define pipe(fd) _pipe(fd, 4096, _O_BINARY)

#endif

using IOStream = boost::iostreams::stream<boost::iostreams::file_descriptor_sink>;

// Capture stderr spam from other libraries and log it properly

struct StderrGrabber {
	IOStream stream;
	std::streambuf* backup;
	std::future<void> logger;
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
		std::array<int,2> fd;
		if (pipe(fd.data()) == -1) {
			SpdLogger::notice(LogSystem::STDERR, "`pipe` returned an error: {}", std::strerror(errno));
			return;
		}
		if (dup2(fd[1], Platform::stderr_fd) < 0) {
			close(fd[0]);
			close(fd[1]);
			return;
		}
		close(fd[1]);
		std::cerr.rdbuf(stream.rdbuf());
		SpdLogger::info(LogSystem::STDERR, "Standard error output redirected here.");
		logger = std::async(std::launch::async, [fdpipe = fd[0]] {
			auto lines = logging::redirect();
			std::array<std::uint8_t, 4096> block;
			while (true) {
				auto n = read(fdpipe, block.data(), block.size());
				if (n <= 0) break;
				lines->feed({block.data(), static_cast<std::size_t>(n)});
				while (lines->advance()) {
					auto bytes = lines->text();
					std::string_view text(reinterpret_cast<char const*>(bytes.data()), bytes.size());
					if (lines->warning()) SpdLogger::warn(LogSystem::STDERR, "stderr redirect: {}", text);
					else SpdLogger::info(LogSystem::STDERR, "stderr redirect: {}", text);
				}
			}
			close(fdpipe);
			if (lines->count()) SpdLogger::notice(LogSystem::STDERR, "{} messages redirected to log.", lines->count());
		});
	}
	~StderrGrabber() {
		if (handle_fd < 0) return;
		if (logger.valid()) {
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
