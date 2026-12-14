#include "log.hh"

#include "configuration.hh"
#include "assets.hh"
#include "platform.hh"
#include "util.hh"

#include <boost/iostreams/device/file_descriptor.hpp>
#include <boost/iostreams/stream.hpp>
#include <fmt/chrono.h>
#include <spdlog/async.h>
#include <spdlog/sinks/base_sink.h>
#include <spdlog/sinks/dist_sink.h>
#include <spdlog/sinks/ostream_sink.h>
#include <spdlog/sinks/null_sink.h>
#include <spdlog/sinks/stdout_color_sinks.h>
#include <spdlog/spdlog.h>

#include <algorithm>
#include <array>
#include <cerrno>
#include <chrono>
#include <cstddef>
#include <cstdlib>
#include <cstdio>
#include <ctime>
#include <fstream>
#include <future>
#include <iostream>
#include <memory>
#include <mutex>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

#if (BOOST_OS_WINDOWS)
#include <cstdint>

// These values were gotten from wincon.h

#define LOGGER_BLUE 0x0001
#define LOGGER_GREEN 0x0002
#define LOGGER_RED 0x0004
#define LOGGER_INTENSITY 0x0008
#define LOGGER_BACKGROUND(color) color<<4

using LoggerColor = std::uint16_t;

#else
#include <spdlog/sinks/ansicolor_sink.h>
using LoggerColor = std::string_view;
#define logger_colors(color) stdout_sink->color
#endif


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

namespace logger_color_codes {
	LoggerColor black = 0;
	LoggerColor red = LOGGER_RED | LOGGER_INTENSITY; // Actually light_red.
	LoggerColor green = LOGGER_GREEN;
	LoggerColor yellow = LOGGER_RED | LOGGER_GREEN | LOGGER_INTENSITY; // Not gonna use it for now.
	LoggerColor blue = LOGGER_BLUE;
	LoggerColor magenta = LOGGER_BLUE | LOGGER_RED | LOGGER_INTENSITY; // Actually light_magenta according to windows, normal magenta is actually purple.
	LoggerColor cyan = LOGGER_BLUE | LOGGER_GREEN | LOGGER_INTENSITY; // Actually light_cyan according to windows, normal cyan is actually light blue.
	LoggerColor white = LOGGER_BLUE | LOGGER_GREEN | LOGGER_RED | LOGGER_INTENSITY;

	LoggerColor yellow_bold = LOGGER_RED | LOGGER_GREEN; // Actually brown, default win console colors are atrocious.
	LoggerColor red_bold = LOGGER_RED; // Actually normal red (which is darker).
	LoggerColor bold_on_red = white | LOGGER_BACKGROUND(LOGGER_RED); 
}
#define logger_colors(color) logger_color_codes::color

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
			std::string line;
			unsigned count = 0;
			bool inError = false;  // The indented lines after an error belong to it (like Xlib's request details)
			for (char ch; read(fdpipe, &ch, 1) == 1;) {
				line += ch;
				if (ch != '\n') continue;

				if ((line.size() < 13 || line.compare(9, 4, "]:::") != 0) && line.find(" / ERROR") == std::string::npos) { // Don't forward our own errors.
					// Errors of libraries show on the console too (such as Xlib's, just before it exits)
					inError = line.find("rror") != std::string::npos || (inError && line.front() == ' ');
					std::string_view const text(line.data(), line.size() - 1);  // Without the newline
					if (inError) SpdLogger::warn(LogSystem::STDERR, "stderr redirect: {}", text);
					else SpdLogger::info(LogSystem::STDERR, "stderr redirect: {}", text);
					++count;
				}
				line.clear();
			}
			close(fdpipe);  // Close this end of pipe
			if (count > 0) {
				SpdLogger::notice(LogSystem::STDERR, "{} messages redirected to log.", count);
			}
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
std::unordered_map<LogSystem, LoggerPtr> SpdLogger::builtLoggers;
namespace {  // Not in SpdLogger, so that log.hh doesn't need the sink headers.
	std::shared_ptr<spdlog::sinks::dist_sink_mt> m_sink;
	// spdlog still formats and queues the messages. Rust owns the files.
	class LogFileSink final : public spdlog::sinks::base_sink<std::mutex> {
		rust::Box<assets::LogFile> file;
		void sink_it_(spdlog::details::log_msg const& message) override {
			spdlog::memory_buf_t line;
			formatter_->format(message, line);
			file->record({reinterpret_cast<std::uint8_t const*>(line.data()), line.size()});
		}
		void flush_() override { file->flush(); }
	  public:
		LogFileSink(fs::path const& path, std::string const& header, bool rolling)
			: file(assets::open_log(assets::bytes(path.u8string()), assets::bytes(header), rolling)) {}
	};
	spdlog::sink_ptr m_profilerSink;
	bool loggingToFile = false;
}
std::shared_mutex SpdLogger::m_LoggerRegistryMutex;
LoggerPtr SpdLogger::m_defaultLogger;
LoggerPtr SpdLogger::m_ProfilerLogger;

SpdLogger::SpdLogger (spdlog::level::level_enum const& consoleLevel) {
	spdlog::init_thread_pool(2048, 1);
	
	initializeSinks(consoleLevel);

	for (const auto& system: LogSystem()) {
		if (system == LogSystem::LOGGER) continue;
		if (system == LogSystem::PROFILER) continue;
		constructLogger(system);
	}
	grabber = std::make_unique<StderrGrabber>();
	std::atexit(onExit);  // Runs before the statics above are destroyed
}

LoggerPtr SpdLogger::constructLogger(const LogSystem system) {
	std::unique_lock lock(m_LoggerRegistryMutex);
	auto newLogger = m_defaultLogger->clone(system);
	try {
		spdlog::register_logger(newLogger);
	}
	catch (spdlog::spdlog_ex const& e) {
		m_defaultLogger->log(spdlog::level::trace, "Logger for system {} was already registered.", system);
	}
	builtLoggers.try_emplace(system, newLogger);
	newLogger->log(spdlog::level::trace, fmt::format("Logger subsystem initialized, system: {}", system));
	return newLogger;
}

void SpdLogger::initializeSinks(spdlog::level::level_enum const& consoleLevel) {
	auto const time = std::chrono::duration_cast<std::chrono::seconds>(std::chrono::system_clock::now().time_since_epoch());
	std::string logHeader(fmt::format(
		"{0:*^80}\n"
		"{1:*^80}\n",
			fmt::format(" {} {} starting, {} ", PACKAGE, VERSION, timeFormat(time, "%Y/%m/%d @ %H:%M:%S")),
			fmt::format(" Logging any events of level {}, or higher. ", spdlog::level::to_string_view(consoleLevel))));
	m_sink = std::make_shared<spdlog::sinks::dist_sink_mt>();
	
	auto stdout_sink = std::make_shared<spdlog::sinks::stdout_color_sink_mt>();
	stdout_sink->set_color(spdlog::level::critical, logger_colors(bold_on_red)); // Error.
	stdout_sink->set_color(spdlog::level::err, logger_colors(yellow)); // Warning.
	stdout_sink->set_color(spdlog::level::warn, logger_colors(green)); // Notice.
	stdout_sink->set_color(spdlog::level::info, logger_colors(white));
	stdout_sink->set_color(spdlog::level::debug, logger_colors(blue));
	stdout_sink->set_color(spdlog::level::trace, logger_colors(cyan));
	
	stdout_sink->set_pattern(formatString); //Need to set it separately for the header.

	auto stderr_sink = std::make_shared<spdlog::sinks::stderr_color_sink_mt>();
	stderr_sink->set_color(spdlog::level::critical, logger_colors(bold_on_red)); // Error.
	stderr_sink->set_color(spdlog::level::err, logger_colors(yellow)); // Warning.
	stderr_sink->set_color(spdlog::level::warn, logger_colors(green)); // Notice.
	stderr_sink->set_color(spdlog::level::info, logger_colors(white));
	stderr_sink->set_color(spdlog::level::debug, logger_colors(blue));
	stderr_sink->set_color(spdlog::level::trace, logger_colors(cyan));
	
	stderr_sink->set_pattern(formatString); //Need to set it separately for the header.

	m_sink->add_sink(stdout_sink);
	m_sink->add_sink(stderr_sink);

	m_defaultLogger = std::make_shared<spdlog::async_logger>(LogSystem{LogSystem::LOGGER}.toString(), m_sink, spdlog::thread_pool(), spdlog::async_overflow_policy::block);
	
	m_defaultLogger->set_level(spdlog::level::trace);
	spdlog::set_default_logger(m_defaultLogger);

	stdout_sink->set_level(consoleLevel); // Set console level before opening file to prevent trace from the file rotation.

	stderr_sink->set_level(spdlog::level::critical);
	auto makeFile = [&](fs::path const& path, bool rolling) -> spdlog::sink_ptr {
		try {
			auto sink = std::make_shared<LogFileSink>(path, logHeader, rolling);
			sink->set_level(consoleLevel == spdlog::level::trace ? consoleLevel : spdlog::level::debug);
			return sink;
		} catch (std::exception const& error) {
			warn(LogSystem::LOGGER, "Cannot start logging to {}: {}", path.u8string(), error.what());
			return {};
		}
	};
	auto file = makeFile(PathCache::getLogFilename(), true);
	loggingToFile = static_cast<bool>(file);
	if (file) m_sink->add_sink(file);
	m_profilerSink = makeFile(PathCache::getProfilerLogFilename(), false);

	auto headerLogger = std::make_shared<spdlog::async_logger>(PACKAGE, stdout_sink, spdlog::thread_pool(), spdlog::async_overflow_policy::block);
	headerLogger->log(spdlog::level::warn, logHeader);
	
	m_sink->set_pattern(formatString);

}

void SpdLogger::toggleProfilerLogger() {
	if (!m_profilerSink) {
		// Profiler calls can still arrive when its file is unavailable.
		if (!m_ProfilerLogger) m_ProfilerLogger = spdlog::null_logger_mt(LogSystem{LogSystem::PROFILER}.toString());
		return;
	}
	if (!m_ProfilerLogger) {
		m_ProfilerLogger = std::make_shared<spdlog::async_logger>(LogSystem{LogSystem::PROFILER}.toString(), m_profilerSink, spdlog::thread_pool(), spdlog::async_overflow_policy::block);
		m_ProfilerLogger->set_level(spdlog::level::trace);
	}
	if (config["graphic/fps"].b() == true && std::find(m_sink->sinks().begin(), m_sink->sinks().end(), m_profilerSink) == m_sink->sinks().end())  {
		m_sink->add_sink(m_profilerSink); // Profiler gets its own log, but we should also include everything else, to help make sense of it.
		m_profilerSink->set_pattern(formatString);
		notice(LogSystem::LOGGER, "Starting profiler... saving log at={}", PathCache::getProfilerLogFilename());
	}
	else {
		m_sink->remove_sink(m_profilerSink);
		notice(LogSystem::LOGGER, "Stopping profiler...");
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
	if (loggingToFile) notice(LogSystem::LOGGER, "More details might be available in {}", PathCache::getLogFilename().u8string());
	m_defaultLogger->flush();
	if (m_ProfilerLogger) m_ProfilerLogger->flush();
	spdlog::shutdown();
}

void SpdLogger::vlog(LogSystem::Values subsystem, spdlog::level::level_enum level, fmt::string_view format, fmt::format_args args) {
	LoggerPtr logger;
	try {
		logger = getLogger(subsystem);
	}
	catch (std::runtime_error const& e) {
		logger = m_defaultLogger;
		logger->log(spdlog::level::critical, e.what());
	}
	if (logger->should_log(level)) logger->log(level, fmt::vformat(format, args));
}

LoggerPtr SpdLogger::getLogger(LogSystem::Values const& loggerName) {
	if (loggerName == LogSystem::LOGGER) {
		return m_defaultLogger;
	}
	if (loggerName == LogSystem::PROFILER) {
		return m_ProfilerLogger;
	}
	LoggerPtr ret;
	try {
		std::shared_lock lock(m_LoggerRegistryMutex);
		ret = builtLoggers.at(loggerName);
	} catch (std::out_of_range const&) {
		// logger not found, did we already build it?
		auto ptr = spdlog::get(subsystemToString(loggerName));
		if (ptr) {
			std::unique_lock lock(m_LoggerRegistryMutex);
			builtLoggers.try_emplace(loggerName, ptr);
			ret = builtLoggers.at(loggerName);
		}
		else {
			ret = constructLogger(loggerName);
		}
	}
	if (ret == nullptr) {
		throw std::runtime_error(fmt::format("Couldn't find nor construct logger for subsystem={}", subsystemToString(loggerName)));
	}
	return ret;
}
