#include "songparser-sm.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"

using namespace SongParserUtil;

SmSongParser::SmSongParser(std::string content) : m_content(std::move(content)) {}

void SmSongParser::parse(Song& song) {
	unsigned line = 0;
	bool const full = song.loadStatus == Song::LoadStatus::HEADER;
	try {
		if (full) prepareNotes(song);
		std::vector<charts::Tempo> tempos;
		for (auto const& t: song.m_bpms) tempos.push_back({t.ts, t.begin, t.step});
		auto chart = charts::stepmania(m_content, line, {tempos.data(), tempos.size()}, full);
		if (!full) importMetadata(song, chart.meta);
		if (song.title.empty() || song.artist.empty()) throw std::runtime_error("Required header fields missing");
		song.m_bpms.clear();
		for (auto const& t: chart.tempos)
			song.m_bpms.emplace_back(t.begin, t.tick, static_cast<float>(15.0 / t.step));
		song.danceTracks = charts::dance_tracks(std::move(chart.tracks), std::move(chart.stops));
		if (full) {
			song.beats.insert(song.beats.end(), chart.beats.begin(), chart.beats.end());
			song.loadStatus = Song::LoadStatus::FULL;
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
