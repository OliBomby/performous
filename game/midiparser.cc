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
			auto voice = file.voice(track, std::move(text), song.start);
			SongParserUtil::importNotes(song, vocal, voice);
		} catch (rust::Error const& e) {
			throw SongParserException(song, e.what());
		}
		song.insertVocalTrack(name, std::move(vocal));
	}
}

void MidiParser::parseHeader(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	MidiFileParser midi(song.midifilename);
	for (auto const& track: midi.tracks) {
		std::string name(track.name);
		if (name.empty() || !track.playable()) continue;
		if (track.vocal) song.insertVocalTrack(name, VocalTrack(name));
		else
			song.instrumentTracks.try_emplace(name, name);
	}
	auto bpm = 6e7 / midi.tempochanges.front().value;
	SongParserUtil::initialBPM(song, static_cast<float>(bpm), 0.0);
	SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", bpm);
}

void MidiParser::parseNotes(Song& song) {
	song.vocalTracks.clear();
	song.instrumentTracks.clear();
	MidiFileParser midi(song.midifilename);
	auto const& file = midi.file;
	auto arrangement = file.arrangement(song.start);
	song.beats.insert(song.beats.end(), arrangement.beats.begin(), arrangement.beats.end());
	for (auto const& track: midi.tracks) {
		if (track.vocal && !track.name.empty()) addVocals(song, file, track, std::string(track.name));
	}
	for (auto const& track: arrangement.instruments) {
		std::string name(track.name);
		auto& instrument = song.instrumentTracks.try_emplace(name, name).first->second;
		for (auto const& lane: track.frets) {
			auto& notes = instrument.nm[lane.pitch];
			notes.reserve(lane.notes.size());
			for (auto const& note: lane.notes) notes.emplace_back(note.begin, note.end);
		}
	}
	if (file.has_bre) song.hasBRE = true;
	if (arrangement.reversed > 0)
		SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", arrangement.reversed, song.midifilename.string());
	for (auto const& section: file.sections) {
		auto name = UnicodeUtil::toTitle(rawText(section.name));
		std::replace(name.begin(), name.end(), '_', ' ');
		song.songsections.emplace_back(name, section.begin);
	}
}
