#include "util.hh"

#include <fmt/chrono.h>

#include <cerrno>
#include <ctime>

std::string timeFormat(std::chrono::seconds const& unixtime, std::string const& format_spec, bool utc) {
	auto const tp = std::chrono::system_clock::time_point(unixtime);
	std::string fmt_string{fmt::format("{{:{}}}", format_spec)};
	if (utc) {
		return fmt::format(fmt::runtime(fmt_string), fmt::gmtime(tp));
	}
	else {
		const auto tt = std::chrono::system_clock::to_time_t(tp);
#ifdef _WIN32
		struct tm ltime;
		errno_t err = localtime_s(&ltime, &tt);
		if (err != EINVAL) {
			return fmt::format(fmt::runtime(fmt_string), ltime);
		}
		else {
		// If local-time conversion fails, just return utc time, no big deal.
			return fmt::format(fmt::runtime(fmt_string), fmt::gmtime(tp));
		}
#else
		struct tm ltime;
		localtime_r(&tt, &ltime);
		if (errno != EOVERFLOW) {
			return fmt::format(fmt::runtime(fmt_string), ltime);
		}
			return fmt::format(fmt::runtime(fmt_string), fmt::gmtime(tp));
#endif
	}
}
