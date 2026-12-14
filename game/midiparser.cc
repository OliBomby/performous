#include "midiparser.hh"
#include "midifile.hh"
#include "song.hh"
#include "assets.hh"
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
			auto voice = file.voice(track, std::move(text), song.chart.info.start);
			SongParserUtil::importNotes(song, vocal, voice);
		} catch (rust::Error const& e) {
			throw SongParserException(song, e.what());
		}
		song.chart.vocals.insert(std::move(vocal));
	}
}

void MidiParser::parseHeader(Song& song) {
	song.chart.vocals.tracks.clear();
	song.chart.band.parts.clear();
	MidiFileParser midi(assets::path(song.chart.midi));
	for (auto const& track: midi.tracks) {
		std::string name(track.name);
		if (name.empty() || !track.playable()) continue;
		if (track.vocal) song.chart.vocals.insert(charts::vocal_part(name, name));
		else
			song.chart.band.add_header(name);
	}
	auto bpm = 6e7 / midi.tempochanges.front().value;
	song.chart.timeline.initial_bpm(static_cast<float>(bpm), 0.0);
	SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", bpm);
}

void MidiParser::parseNotes(Song& song) {
	song.chart.vocals.tracks.clear();
	song.chart.band.parts.clear();
	MidiFileParser midi(assets::path(song.chart.midi));
	auto const& file = midi.file;
	auto arrangement = file.arrangement(song.chart.info.start);
	song.chart.timeline.append_beats(std::move(arrangement.beats));
	for (auto const& track: midi.tracks) {
		if (track.vocal && !track.name.empty()) addVocals(song, file, track, std::string(track.name));
	}
	song.chart.band.parts = std::move(arrangement.instruments);
	if (file.has_bre) song.chart.has_bre = true;
	if (arrangement.reversed > 0)
		SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", arrangement.reversed, assets::path(song.chart.midi).string());
	for (auto const& section: file.sections) {
		auto name = UnicodeUtil::toTitle(rawText(section.name));
		std::replace(name.begin(), name.end(), '_', ' ');
		song.chart.timeline.sections.push_back({section.begin, rust::String(name)});
	}
}
