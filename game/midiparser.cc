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
		auto vocal = charts::vocal_part(name, name);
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
		song.vocalTracks.insert(std::move(vocal));
	}
}

void MidiParser::parseHeader(Song& song) {
	song.vocalTracks.tracks.clear();
	song.instrumentTracks.parts.clear();
	MidiFileParser midi(song.midifilename);
	for (auto const& track: midi.tracks) {
		std::string name(track.name);
		if (name.empty() || !track.playable()) continue;
		if (track.vocal) song.vocalTracks.insert(charts::vocal_part(name, name));
		else
			song.instrumentTracks.add_header(name);
	}
	auto bpm = 6e7 / midi.tempochanges.front().value;
	song.timeline.initial_bpm(static_cast<float>(bpm), 0.0);
	SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", bpm);
}

void MidiParser::parseNotes(Song& song) {
	song.vocalTracks.tracks.clear();
	song.instrumentTracks.parts.clear();
	MidiFileParser midi(song.midifilename);
	auto const& file = midi.file;
	auto arrangement = file.arrangement(song.start);
	song.timeline.append_beats(std::move(arrangement.beats));
	for (auto const& track: midi.tracks) {
		if (track.vocal && !track.name.empty()) addVocals(song, file, track, std::string(track.name));
	}
	song.instrumentTracks.parts = std::move(arrangement.instruments);
	if (file.has_bre) song.hasBRE = true;
	if (arrangement.reversed > 0)
		SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", arrangement.reversed, song.midifilename.string());
	for (auto const& section: file.sections) {
		auto name = UnicodeUtil::toTitle(rawText(section.name));
		std::replace(name.begin(), name.end(), '_', ' ');
		song.timeline.sections.push_back({section.begin, rust::String(name)});
	}
}
