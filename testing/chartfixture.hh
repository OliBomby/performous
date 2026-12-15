#pragma once

#include "game/assets.hh"
#include "game/song.hh"

inline void setSource(Song& chart, fs::path const& folder, fs::path const& file = {}) {
	chart.set_source(assets::bytes(folder.u8string()), assets::bytes(file.u8string()));
}

inline library::Source readChart(Song& chart) {
	library::ParseReport report{};
	try {
		return chart.read_source(chartLocale(), report);
	} catch (rust::Error const& e) {
		throw SongParserException(chart, e.what(), report.line, report.warn);
	}
}

inline void parseChart(Song& chart, charts::Format format, std::string_view bytes) {
	library::ParseReport report{};
	try {
		chart.parse_song(chartLocale(), format,
			{reinterpret_cast<std::uint8_t const*>(bytes.data()), bytes.size()}, report);
	} catch (rust::Error const& e) {
		throw SongParserException(chart, e.what(), report.line, report.warn);
	}
}
