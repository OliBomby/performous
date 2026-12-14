#include "songparser-xml.hh"
#include "performous-core/src/charts.rs.h"
#include "songparserutil.hh"
#include "unicode.hh"

XmlSongParser::XmlSongParser(std::string content) : m_content(std::move(content)) {}

void XmlSongParser::parse(Song& song) {
	using namespace SongParserUtil;
	try {
		auto encoding = charts::xml_encoding({reinterpret_cast<std::uint8_t const*>(m_content.data()), m_content.size()});
		std::string converted;
		if (!encoding.empty()) {
			Converter(std::string(encoding)).convertToUTF16(m_content).toUTF8String(converted);
		}
		auto const& xml = encoding.empty() ? m_content : converted;
		if (song.chart.status != library::LoadStatus::Header) {
			auto header = charts::xml_header(xml, _("Together"));
			song.chart.info.artist = std::move(header.artist);
			song.chart.info.title = std::move(header.title);
			song.chart.timeline.initial_bpm(header.bpm, 0.0);
			song.chart.vocals.xml_singers(std::move(header.singers));
			finishHeader(song);
			return;
		}

		prepareNotes(song);
		auto const& tempos = song.chart.timeline.tempos;
		auto tracks = charts::xml_notes(xml, {tempos.data(), tempos.size()}, song.chart.vocals.tracks.size());
		// Form the combined line before the individual singers are normalized.
		auto index = song.chart.vocals.find("Together");
		if (index < song.chart.vocals.tracks.size()) {
			if (index >= tracks.size() || tracks[index].voice.notes.empty()) {
				auto combined = charts::together({tracks.data(), tracks.size()});
				if (index < tracks.size()) tracks[index].voice = std::move(combined);
				else importNotes(song, song.chart.vocals.tracks.at(index), combined);
			}
		}
		auto vocal = song.chart.vocals.tracks.begin();
		for (auto& melody: tracks) {
			importNotes(song, *vocal, melody.voice);
			for (auto& part: melody.sections)
				song.chart.timeline.sections.push_back(std::move(part));
			++vocal;
		}
		song.chart.status = library::LoadStatus::Full;
	} catch (SongParserException const&) {
		throw;
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), 0, false);
	}
}
