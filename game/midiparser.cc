#include "midiparser.hh"
#include "midifile.hh"
#include "song.hh"
#include "songparserutil.hh"
#include "unicode.hh"
#include "rust/cxx.h"

#include <algorithm>

namespace {
	std::string_view rawText(rust::Vec<std::uint8_t> const& bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	void addVocals(Song& song, midi::File const& file, midi::Track const& track, std::string const& name) {
		VocalTrack vocal(name);
		rust::Vec<rust::String> text;
		text.reserve(track.lyrics.size());
		for (auto const& lyric: track.lyrics)
			text.emplace_back(UnicodeUtil::convertToUTF8(rawText(lyric.text)));
		try {
			for (auto const& s: file.syllables(track, std::move(text), song.start)) {
				Note n;
				n.begin = s.begin;
				n.end = s.end;
				n.note = s.pitch;
				n.notePrev = s.previous;
				n.type = static_cast<Note::Type>(s.kind);
				n.syllable = std::string(s.text);
				if (n.type != Note::Type::SLEEP) {
					vocal.noteMin = std::min(vocal.noteMin, n.note);
					vocal.noteMax = std::max(vocal.noteMax, n.note);
				}
				vocal.notes.push_back(std::move(n));
			}
		} catch (rust::Error const& e) {
			throw SongParserException(song, e.what());
		}
		song.insertVocalTrack(name, vocal);
	}
}

void MidiParser::parseHeader(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	MidiFileParser midi(song.midifilename);
	for (auto const& track: midi.tracks) {
		std::string name(track.name);
		if (name.empty()) continue;
		if (track.vocal) song.insertVocalTrack(name, VocalTrack(name));
		else if (std::any_of(track.lanes.begin(), track.lanes.end(), [](auto const& l) { return l.notes.size() > 3; }))
			song.instrumentTracks.try_emplace(name, name);
	}
	auto bpm = 6e7 / midi.tempochanges.front().value;
	SongParserUtil::addBPM(song, 0, static_cast<float>(bpm), 0.0);
	SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", bpm);
}

void MidiParser::parseNotes(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	MidiFileParser midi(song.midifilename);
	auto const& file = midi.file;
	unsigned reversed = 0;
	auto const end = static_cast<std::uint64_t>(file.ts_last) + file.division;
	for (std::uint64_t t = 0; t < end; t += file.division)
		song.beats.push_back(file.seconds(static_cast<std::uint32_t>(t)) + song.start);
	for (auto const& track: midi.tracks) {
		std::string name(track.name);
		if (name.empty()) continue;
		if (track.vocal) {
			addVocals(song, file, track, name);
			continue;
		}
		auto& instrument = song.instrumentTracks.try_emplace(name, name).first->second;
		double trackEnd = 0.0;
		for (auto const& lane: track.lanes) {
			auto& notes = instrument.nm[lane.pitch];
			notes.reserve(notes.size() + lane.notes.size());
			for (auto const& n: lane.notes) {
				double begin = file.seconds(n.begin) + song.start;
				double finish = file.seconds(n.end) + song.start;
				if (finish == 0) continue;
				if (begin > finish) {
					if (!almostEqual(begin, finish, 0.001)) { ++reversed; continue; }
					finish = begin;
				}
				notes.emplace_back(begin, finish);
				trackEnd = std::max(trackEnd, finish);
			}
		}
		if (trackEnd < 1.0) song.instrumentTracks.erase(name);
	}
	if (file.has_bre) song.hasBRE = true;
	if (reversed > 0)
		SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", reversed, song.midifilename.string());
	for (auto const& section: file.sections) {
		auto name = UnicodeUtil::toTitle(rawText(section.name));
		std::replace(name.begin(), name.end(), '_', ' ');
		song.songsections.emplace_back(name, section.begin);
	}
}
