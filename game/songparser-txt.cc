#include "songparser-txt.hh"

#include "fs.hh"
#include "log.hh"
#include "songparserutil.hh"
#include "unicode.hh"
#include "util.hh"

#include <fmt/format.h>

#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"
#include <iterator>
#include <stdexcept>

/// @file
/// Functions used for parsing the UltraStar TXT song format

using namespace SongParserUtil;

TxtSongParser::TxtSongParser(std::string content) : m_ss(std::move(content)) {}

bool TxtSongParser::getline(std::string& line) { return SongParserUtil::getLine(m_ss, line, m_linenum); }

void TxtSongParser::parse(Song& song) {
	try {
		SongParserUtil::parseSong(song,
			[this](Song& s) { txtParseHeader(s); },
			[this](Song& s) { txtParse(s); SongParserUtil::finalize(s, 0, 0, m_gap); });
	}
	catch (SongParserException&) {
		throw;
	}
	catch (std::exception& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), m_linenum, false);
	}
}

/// 'Magick' to check if this file looks like correct format
bool TxtSongParser::check(std::string const& data) {
	return data.size() >= 2 && data[0] == '#' && data[1] >= 'A' && data[1] <= 'Z';
}

/// Parse header data for Songs screen
void TxtSongParser::txtParseHeader(Song& song) {
	std::string line;
	song.insertVocalTrack(TrackName::VOCAL_LEAD, VocalTrack(TrackName::VOCAL_LEAD)); // Dummy note to indicate there is a track
	while (getline(line) && txtParseField(song, line)) {}
	if (song.title.empty() || song.artist.empty()) throw SongParserException(song, "Required header fields missing", 0);
	if (!fs::exists(song.music[TrackName::BGMUSIC]))
	{
		song.loadStatus = Song::LoadStatus::PARSERERROR;
		SpdLogger::error(LogSystem::SONGPARSER, "TXT Parser ({}) -- Required song file is not available at path={}", song.filename, song.music[TrackName::BGMUSIC].string());
	}
	if (m_bpm != 0.0f)
		addBPM(song, 0, m_bpm, m_gap);
}

namespace {
	void importVoice(Song& song, std::string const& name, charts::Voice const& voice) {
		if (voice.notes.empty()) {
			song.eraseVocalTrack(name);
			return;
		}
		SongParserUtil::importNotes(song.getVocalTrack(name), voice);
	}
}

void TxtSongParser::txtParse(Song& song) {
	std::string line;
	song.vocalTracks.clear();
	song.insertVocalTrack(TrackName::VOCAL_LEAD, VocalTrack(TrackName::VOCAL_LEAD));
	song.insertVocalTrack(DUET_P2, VocalTrack(DUET_P2));
	while (getline(line) && txtParseField(song, line)) {}
	line.push_back('\n');
	line.append(std::istreambuf_iterator<char>{m_ss}, {});
	try {
		auto parsed = charts::ultrastar(line, m_linenum, m_bpm, m_gap, m_relative);
		song.m_bpms.clear();
		for (auto const& t: parsed.tempos)
			song.m_bpms.emplace_back(t.begin, t.tick, static_cast<float>(15.0 / t.step));
		for (auto n: parsed.short_notes)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}, line {}) -- Notes must have positive durations.", song.filename, n);
		for (auto const& warning: parsed.warnings) {
			if (!song.b0rked.empty()) song.b0rked += "\n";
			song.b0rked += std::string(warning);
			SpdLogger::notice(LogSystem::SONGPARSER, "TXT Parser ({}) -- {}.", song.filename, std::string(warning));
		}
		for (unsigned i = 0; i < parsed.skipped_breaks; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Phrase formed by a single syllable is most likely our fault, We'll skip the break.", song.filename);
		for (unsigned i = 0; i < parsed.overlaps; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Will try to fix overlap (most likely between both singers) with a linebreak.", song.filename);
		importVoice(song, TrackName::VOCAL_LEAD, parsed.lead);
		importVoice(song, DUET_P2, parsed.second);
		if (song.hasDuet()) {
			auto name = song.getVocalTrack(TrackName::VOCAL_LEAD).name + " & " + song.getVocalTrack(DUET_P2).name;
			song.insertVocalTrack(DUET_BOTH, name);
			importVoice(song, DUET_BOTH, parsed.duet);
		}
	} catch (rust::Error const& e) {
		throw SongParserException(song, e.what(), m_linenum);
	}
}

bool TxtSongParser::txtParseField(Song& song, std::string const& line) {
	if (line.empty()) return true;
	if (line[0] != '#') return false;
	std::string::size_type pos = line.find(':');
	if (pos == std::string::npos) throw SongParserException(song, "Invalid txt format, should be #key:value", m_linenum);
	std::string key = UnicodeUtil::toUpper(trim(line.substr(1, pos - 1)));
	std::string value = trim(line.substr(pos + 1));
	if (value.empty()) return true;

	// Parse header data that is stored in the parser rather than in song (and thus needs to be read every time)
	if (key == "BPM") assign(m_bpm, value);
	else if (key == "RELATIVE") assign(m_relative, value);
	else if (key == "GAP") { assign(m_gap, value); m_gap *= 1e-3; }
	else if (key == "DUETSINGERP1" || key == "P1") song.insertVocalTrack(TrackName::VOCAL_LEAD, VocalTrack(value.substr(value.find_first_not_of(" "))));
	// Strong hint that this is a duet, so it will be readily displayed with two singers in browser and properly filtered
	else if (key == "DUETSINGERP2" || key == "P2") song.insertVocalTrack(DUET_P2, VocalTrack(value.substr(value.find_first_not_of(" "))));

	if (song.loadStatus >= Song::LoadStatus::HEADER) return true;  // Only re-parsing now, skip any other data

	// Parse header data that is directly stored in song
	if (key == "TITLE") song.title = value.substr(value.find_first_not_of(" :"));
	else if (key == "ARTIST") song.artist = value.substr(value.find_first_not_of(" "));
	else if (key == "EDITION") song.edition = value.substr(value.find_first_not_of(" "));
	else if (key == "GENRE") song.genre = value.substr(value.find_first_not_of(" "));
	else if (key == "CREATOR") song.creator = value.substr(value.find_first_not_of(" "));
	else if (key == "COVER") song.cover = absolute(value, song.path);
	else if (key == "MP3" || key == "AUDIO") song.music[TrackName::BGMUSIC] = absolute(value, song.path);
	else if (key == "INSTRUMENTAL") song.music[TrackName::INSTRUMENTAL] = absolute(value, song.path);
	else if (key == "VOCALS") song.music[TrackName::VOCAL_LEAD] = absolute(value, song.path);
	else if (key == "VIDEO") song.video = absolute(value, song.path);
	else if (key == "BACKGROUND") song.background = absolute(value, song.path);
	else if (key == "START") assign(song.start, value);
	else if (key == "END") assign(song.end, value);
	else if (key == "YEAR") assign(song.year, value);
	else if (key == "VIDEOGAP") assign(song.videoGap, value);
	else if (key == "PREVIEWSTART") assign(song.preview_start, value);
	else if (key == "LANGUAGE") song.language = value.substr(value.find_first_not_of(" "));
	else if (key == "PROVIDEDBY") song.providedBy = value.substr(value.find_first_not_of(" "));
	else if (key == "COMMENT") song.comment = value.substr(value.find_first_not_of(" "));
	else if (key == "TAGS") song.tags = value.substr(value.find_first_not_of(" "));
	return true;
}
