#include "songparser-ini.hh"

#include "fs.hh"
#include "performous-core/src/charts.rs.h"
#include "midiparser.hh"
#include "songparserutil.hh"

#include <fmt/format.h>

#include <stdexcept>
/// @file
/// Functions used for parsing the Frets on Fire INI song format

using namespace SongParserUtil;

IniSongParser::IniSongParser(std::string content) : m_content(std::move(content)) {}

void IniSongParser::parse(Song& song) {
	try {
		SongParserUtil::parseSong(song,
			[this](Song& s) { iniParseHeader(s); },
			[](Song& s) { MidiParser::parseNotes(s); SongParserUtil::finalize(s, 0, 0, 0.0); });
	}
	catch (SongParserException&) {
		throw;
	}
	catch (std::exception& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), m_linenum, false);
	}
}

/// Parse header data for Songs screen
void IniSongParser::iniParseHeader(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	importMetadata(song, charts::ini_header(m_content, m_linenum));
	if (song.title.empty() || song.artist.empty()) {
		throw std::runtime_error("Required header fields missing");
	}
}
