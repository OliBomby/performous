#include "songparser-sm.hh"
#include "songparserutil.hh"
#include "assets.hh"

using namespace SongParserUtil;

SmSongParser::SmSongParser(std::string content) : m_content(std::move(content)) {}

void SmSongParser::parse(Song& song) {
	unsigned line = 0;
	bool const full = song.chart.status == library::LoadStatus::Header;
	try {
		if (full) prepareNotes(song);
		song.chart.read_sm(m_content, assets::bytes(song.path.u8string()), line);
		if (!full) finishHeader(song);
	} catch (SongParserException const&) {
		throw;
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	}
}
