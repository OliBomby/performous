#include "players.hh"
#include "configuration.hh"
#include "i18n.hh"
#include "unicode.hh"
#include "util.hh"

#include <fmt/format.h>
#include <unicode/stsearch.h>

namespace {
	struct PlayerSearch final: profiles::NameSearch {
		explicit PlayerSearch(rust::Str text):
		  term(icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(std::string(text)))) {}

		bool matches(rust::Str text) override {
			auto name = icu::UnicodeString::fromUTF8(std::string(text));
			icu::StringSearch search(term, name, UnicodeUtil::m_searchCollator.get(), nullptr, error);
			return search.first(error) != USEARCH_DONE;
		}

		icu::UnicodeString term;
		icu::ErrorCode error;
	};

	struct DesktopResources final: profiles::Resources {
		std::unique_ptr<profiles::NameSearch> search(rust::Str text) const override {
			return std::make_unique<PlayerSearch>(text);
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
