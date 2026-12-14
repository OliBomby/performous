#include "songparser-sm.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"

using namespace SongParserUtil;

SmSongParser::SmSongParser(std::string content) : m_content(std::move(content)) {}

void SmSongParser::parse(Song& song) {
	unsigned line = 0;
	bool const full = song.chart.status == library::LoadStatus::Header;
	try {
		if (full) prepareNotes(song);
		auto const& tempos = song.chart.timeline.tempos;
		auto chart = charts::stepmania(m_content, line, {tempos.data(), tempos.size()}, full);
		if (!full) importMetadata(song, chart.meta);
		if (song.chart.info.title.empty() || song.chart.info.artist.empty()) throw std::runtime_error("Required header fields missing");
		song.chart.timeline.tempos = std::move(chart.tempos);
		song.chart.dance = charts::dance_tracks(std::move(chart.tracks), std::move(chart.stops));
		if (full) {
			song.chart.timeline.append_beats(std::move(chart.beats));
			song.chart.status = library::LoadStatus::Full;
		} else {
			song.dropNotes();
			finishHeader(song);
		}
	} catch (SongParserException const&) {
		throw;
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	}
}
