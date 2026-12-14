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
		if (song.loadStatus == Song::LoadStatus::HEADER) {
			prepareNotes(song);
			MidiParser::parseNotes(song);
			song.loadStatus = Song::LoadStatus::FULL;
		} else {
			iniParseHeader(song);
			finishHeader(song);
		}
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
	song.vocalTracks.tracks.clear();
	song.instrumentTracks.parts.clear();
	importMetadata(song, charts::ini_header(m_content, m_linenum));
	if (song.title.empty() || song.artist.empty()) {
		throw std::runtime_error("Required header fields missing");
	}
}
