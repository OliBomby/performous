#include "players.hh"
#include "configuration.hh"
#include "i18n.hh"
#include "unicode.hh"
#include "util.hh"

#include <fmt/format.h>

namespace {
	struct DesktopResources final: profiles::Resources {
		std::unique_ptr<encoding::Search> matcher() const override {
			return std::make_unique<UnicodeSearch>();
		}

		settings::Registry const& settings() const noexcept override { return *config.live; }

		rust::String points(std::uint32_t score) const override {
			return rust::String(fmt::format(_("You reached {0} points!"), score));
		}

		rust::String number(std::uint32_t score) const override {
			return rust::String(fmt::format("{:>10L}", score));
		}

		rust::String date(std::int64_t timestamp, rust::Str format) const override {
			return rust::String(timeFormat(std::chrono::seconds(timestamp), std::string(format)));
		}
	};
}

profiles::Resources const& profiles::resources() {
	static DesktopResources const desktop;
	return desktop;
}
