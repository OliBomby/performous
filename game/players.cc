#include "players.hh"
#include "configuration.hh"
#include "fs.hh"
#include "log.hh"
#include "unicode.hh"
#include "util.hh"

#include <algorithm>
#include <unicode/stsearch.h>

namespace {
	struct DesktopResources final: profiles::Resources {
		rust::Vec<std::uint8_t> image(rust::Str name, std::uint32_t id, rust::Str picture) const override {
			rust::Vec<std::uint8_t> path;
			try {
				auto file = findFile(fs::path("pictures") / std::string(picture)).u8string();
				path.reserve(file.size());
				for (auto byte: file) path.push_back(static_cast<std::uint8_t>(byte));
			} catch (std::runtime_error const& e) {
				SpdLogger::error(LogSystem::DATABASE, "Error finding player picture for player {}, id={}, exception={}.", std::string(name), id, e.what());
			}
			return path;
		}

		std::uint32_t minimum_score() const override {
			return config["game/highscore_minimum"].ui();
		}

		rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const override {
			std::string converted;
			std::string_view text(reinterpret_cast<char const*>(bytes.data()), bytes.size());
			Converter(std::string(encoding)).convertToUTF16(text).toUTF8String(converted);
			return rust::String(converted);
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

void profiles::filter(Profiles& players, rust::Str text) {
	if (text.empty()) return players.show_all();
	auto indices = players.ordered();
	try {
		auto entries = players.entries();
		auto term = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(std::string(text)));
		icu::ErrorCode error;
		auto end = std::remove_if(indices.begin(), indices.end(), [&](std::size_t index) {
			auto name = icu::UnicodeString::fromUTF8(std::string(entries.at(index).name));
			icu::StringSearch search(term, name, UnicodeUtil::m_searchCollator.get(), nullptr, error);
			return search.first(error) == USEARCH_DONE;
		});
		indices.truncate(static_cast<std::size_t>(end - indices.begin()));
	} catch (...) {
		return players.show_all();
	}
	players.apply_filter({indices.data(), indices.size()});
}
