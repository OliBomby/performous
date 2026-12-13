#include "songparser-sm.hh"

#include "fs.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"

#include <fmt/format.h>

#include <algorithm>
#include <iterator>
#include <stdexcept>

/// @file
/// Functions used for parsing the StepMania SM format

using namespace SongParserUtil;

SmSongParser::SmSongParser(std::string content) : m_ss(std::move(content)) {}

bool SmSongParser::getline(std::string& line) { return SongParserUtil::getLine(m_ss, line, m_linenum); }

void SmSongParser::parse(Song& song) {
	try {
		SongParserUtil::parseSong(song,
			// TODO: Songparser drops parsed notes, remove this once smParseHeader is more intelligent
			[this](Song& s) { smParseHeader(s); s.dropNotes(); },  // Hack: drop notes here (load again when playing the song)
			[this](Song& s) {
				s.stops.clear();
				s.danceTracks.clear();
				smParseHeader(s);
				SongParserUtil::finalize(s, m_tsPerBeat, m_tsEnd, m_gap);
			});
	}
	catch (SongParserException&) {
		throw;
	}
	catch (std::exception& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), m_linenum, false);
	}
}

/// 'Magick' to check if this file looks like correct format
bool SmSongParser::check(std::string const& data) {
	if (data.size() < 2 || data[0] != '#' || data[1] < 'A' || data[1] > 'Z') return false;
	for (char ch: data) {
		if (ch == '\n') return false;
		if (ch == ';') return true;
	}
	return false;
}

/// Parse header data for Songs screen
void SmSongParser::smParseHeader(Song& song) {
	std::string line;
	if (!song.danceTracks.empty()) { song.danceTracks.clear(); }
	// Parse the the entire file
	while (getline(line) && smParseField(song, line)) {}
	if (song.danceTracks.empty() ) throw std::runtime_error("No note data in the file");
	if (song.title.empty() || song.artist.empty()) throw std::runtime_error("Required header fields missing");
	// Convert stops to the format required in Song
	song.stops.resize(m_stops.size());
	for (std::size_t i = 0; i < m_stops.size(); ++i) {
		song.stops[i] = smStopConvert(song, m_stops[i]);
	}
	m_tsPerBeat = 4;
}

bool SmSongParser::smParseField(Song& song, std::string line) {
	trim(line);
	if (line.empty()) return true;
	if (line.substr(0, 2) == "//") return true; //jump over possible comments
	if (line[0] == ';') return true; // HACK: Skip ; left over from previous field

	//Here the data contained by the current line is separated in key and value.
	//However, because of the differing format of notedata the value is analyzed only if key is not NOTES
	std::string::size_type pos = line.find(':');
	if (pos == std::string::npos) throw std::runtime_error("Invalid sm format, should be #key:value");
	std::string key = trim(line.substr(1, pos - 1));
	if (key == "NOTES") {
		std::vector<charts::Tempo> tempos;
		for (auto const& t: song.m_bpms) tempos.push_back({t.ts, t.begin, t.step});
		std::string input(std::istreambuf_iterator<char>{m_ss}, {});
		for (auto const& track: charts::steps(input, {tempos.data(), tempos.size()}, m_linenum, m_tsEnd)) {
			Notes notes;
			notes.reserve(track.arrows.size());
			for (auto const& a: track.arrows) {
				auto& note = notes.emplace_back();
				note.type = static_cast<Note::Type>(a.kind);
				note.begin = a.begin;
				note.end = a.end;
				note.phase = a.phase;
				note.note = static_cast<float>(a.panel);
			}
			std::string description(track.description);
			song.danceTracks[std::string(track.mode)].try_emplace(
				static_cast<DanceDifficulty>(track.difficulty), description, notes);
		}
		return false;
	}
	std::string value = trim(line.substr(pos + 1));
	//In case the value continues to several lines, all text before the ending character ';' is read to single line.
	while (value.empty() || value.back() != ';') {
		std::string str;
		if (!getline (str)) throw std::runtime_error("Invalid format, semicolon missing after value of " + key);
		value += trim(str);
	}
	value = value.substr(0, value.size() - 1);	//Here the end character(';') is eliminated
	if (value.empty()) return true;

	// Parse header data that is stored in the parser rather than in song (and thus needs to be read every time)
	if (key == "OFFSET") { assign(m_gap, value); m_gap *= -1; }
	else if (key == "BPMS"){
			std::istringstream iss(value);
			double ts, bpm;
			char chr;
			while (iss >> ts >> chr >> bpm) {
				if (ts == 0.0) m_bpm = static_cast<float>(bpm);
				addBPM(song, ts * 4.0, m_bpm, m_gap);
				if (!(iss >> chr)) break;
			}
	}
	else if (key == "STOPS"){
			std::istringstream iss(value);
			double beat, sec;
			char chr;
			while (iss >> beat >> chr >> sec) {
				m_stops.push_back(std::make_pair(beat * 4.0, sec));
				if (!(iss >> chr)) break;
			}
	}

	if (song.loadStatus >= Song::LoadStatus::HEADER) return true;  // Only re-parsing now, skip any other data

	// Parse header data that is directly stored in song
	if (key == "TITLE") song.title = value.substr(value.find_first_not_of(" :"));
	else if (key == "ARTIST") song.artist = value.substr(value.find_first_not_of(" "));
	else if (key == "BANNER") song.cover = absolute(value, song.path);
	else if (key == "MUSIC") song.music[TrackName::BGMUSIC] = absolute(value, song.path);
	else if (key == "BACKGROUND") song.background = absolute(value, song.path);
	else if (key == "SAMPLESTART") assign(song.preview_start, value);
	/*.sm fileformat has also the following constants but they are ignored in this version of the parser:
	#SUBTITLE
	#TITLETRANSLIT
	#SUBTITLETRANSLIT
	#ARTISTTRANSLIT
	#CREDIT
	#CDTITLE
	#SAMPLESTART
		#SAMPLELENGTH
	#SELECTABLE
	#BGCHANGE
	*/
	// Add beat info to song
	return true;
}
/// Convert a stop into <time, duration> (as stored in the song)
std::pair<double, double> SmSongParser::smStopConvert(Song& song, std::pair<double, double> s) {
	s.first = tsTime(song, s.first, m_gap);
	return s;
}
