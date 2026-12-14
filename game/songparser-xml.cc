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
		if (song.loadStatus != Song::LoadStatus::HEADER) {
			auto header = charts::xml_header(xml, _("Together"));
			song.artist = std::string(header.artist);
			song.title = std::string(header.title);
			addBPM(song, 0, header.bpm, 0.0);
			song.vocalTracks.clear();
			for (auto const& singer: header.singers)
				song.insertVocalTrack(std::string(singer.id), VocalTrack(std::string(singer.name)));
			finishHeader(song);
			return;
		}

		prepareNotes(song);
		std::vector<charts::Tempo> tempos;
		for (auto const& t: song.m_bpms) tempos.push_back({t.ts, t.begin, t.step});
		auto tracks = charts::xml_notes(xml, {tempos.data(), tempos.size()}, song.vocalTracks.size());
		auto vocal = song.vocalTracks.begin();
		for (auto const& melody: tracks) {
			importNotes(vocal->second, melody.voice);
			for (auto const& part: melody.sections)
				song.songsections.emplace_back(std::string(part.name), part.begin);
			++vocal;
		}
		finalize(song, 0, 0, 0.0);
		song.loadStatus = Song::LoadStatus::FULL;
	} catch (SongParserException const&) {
		throw;
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), 0, false);
	}
}
