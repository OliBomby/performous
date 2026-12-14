#pragma once

#include "chrono.hh"
#include "log.hh"
#include "performous-core/src/profiler.rs.h"

#include <string>

/// Forward steady-clock samples and flush the report on every exit path.
class Profiler {
public:
	explicit Profiler(std::string const& name): m_name(name), m_profile{ticks(), {}} {}
	~Profiler() { dump(); }

	void operator()(rust::Str tag) {
		m_profile.checkpoint(tag, ticks());
	}

	void dump() {
		if (m_profile.checkpoints.empty()) return;
		SpdLogger::debug(LogSystem::PROFILER, std::string(m_profile.report(m_name)));
	}

private:
	static std::int64_t ticks() {
		return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch()).count();
	}
	std::string m_name;
	profiling::Profile m_profile;
};
