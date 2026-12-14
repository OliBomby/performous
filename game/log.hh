#pragma once

#include "performous-core/src/logging.rs.h"
#include <fmt/format.h>
#include <memory>
#include <string>
#include <utility>

using LogSystem = logging::System;
using LogLevel = logging::Level;

struct StderrGrabber;

class SpdLogger {
  public:
	SpdLogger(LogLevel consoleLevel = LogLevel::Info);
	~SpdLogger();

	// A format string and its arguments, checked at compile time.
	template <typename... Args>
	static void log(LogSystem subsystem, LogLevel level, fmt::format_string<Args...> format, Args &&...args) {
#if FMT_VERSION >= 100000  // format_string::get() is new in fmt 10
		vlog(subsystem, level, format.get(), fmt::make_format_args(args...));
#else
		vlog(subsystem, level, format, fmt::make_format_args(args...));
#endif
	}
	// A single message (or value), printed as is.
	template <typename T>
	static void log(LogSystem subsystem, LogLevel level, T const& message) {
		vlog(subsystem, level, "{}", fmt::make_format_args(message));
	}

	static void toggleProfilerLogger();

	template <typename... Args>
	static void error(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Error, std::forward<Args>(args)...); }
	
	// For convenience, let's use both.
	template <typename... Args>
	static void warn(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Warning, std::forward<Args>(args)...); }
	template <typename... Args>
	static void warning(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Warning, std::forward<Args>(args)...); }

	template <typename... Args>
	static void notice(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Notice, std::forward<Args>(args)...); }
	
	template <typename... Args>
	static void info(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Info, std::forward<Args>(args)...); }

	template <typename... Args>
	static void debug(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Debug, std::forward<Args>(args)...); }
	
	template <typename... Args>
	static void trace(LogSystem subsystem, Args &&...args) { log(subsystem, LogLevel::Trace, std::forward<Args>(args)...); }

	static bool initialized() { return logging::active(); }

	inline static const std::string newLineDec = "             └---"; // new line decorator.
  private:
	static void vlog(LogSystem subsystem, LogLevel level, fmt::string_view format, fmt::format_args args);
	static std::unique_ptr<StderrGrabber> grabber;
	/// Point to the log file and flush the logs
	static void finish();
	/// At exit(), when ~SpdLogger has not run: a library ended the program (Xlib does on an X error)
	static void onExit();

};
