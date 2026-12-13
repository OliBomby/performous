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

/// 'Magick' to check if this file looks like correct format
bool IniSongParser::check(std::string const& data) {
	return charts::is_ini(data);
}

/// Parse header data for Songs screen
void IniSongParser::iniParseHeader(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	unsigned end = 0;
	for (auto const& field: charts::ini_fields(m_content, end)) {
		m_linenum = field.line;
		std::string key(field.key);
		std::string value(field.value);
		// Supported tags
		if (key == "cassettecolor") continue; // Ignore.
		if (key == "name") song.title = value;
		else if (key == "artist") song.artist = value;
		else if (key == "cover") song.cover = absolute(value, song.path);
		else if (key == "background") song.background = absolute(value, song.path);
		else if (key == "video") song.video = absolute(value, song.path);
		else if (key == "genre") song.genre = value;
		else if (key == "frets") song.creator = value;
		else if (key == "delay") { assign(song.start, value); song.start/=1000.0; }
		else if (key == "video_start_time") { assign(song.videoGap, value); song.videoGap/=1000.0; }
		else if (key == "preview_start_time") { assign(song.preview_start, value); song.preview_start/=1000.0; }
		// Before adding other tags: they should be checked with the already-existing tags in FoF format; in case any tag doesn't exist there, it should be discussed with FoFiX developers before adding it here.
	}
	m_linenum = end;
	if (song.title.empty() || song.artist.empty()) {
		throw std::runtime_error("Required header fields missing");
	}
}
