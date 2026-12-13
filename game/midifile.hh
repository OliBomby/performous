#pragma once

#include "fs.hh"
#include "performous-core/src/midi.rs.h"

/// Filesystem adapter. Rust owns the parsed chart, including raw lyric bytes.
class MidiFileParser {
public:
	explicit MidiFileParser(fs::path const& path);
	MidiFileParser(MidiFileParser const&) = delete;
	MidiFileParser& operator=(MidiFileParser const&) = delete;
	static constexpr std::uint32_t defaultTempo = 500000;
	midi::File const file;
	auto get_seconds(std::uint32_t tick) const { return file.seconds(tick); }
	rust::Vec<midi::Track> const& tracks = file.tracks;
	rust::Vec<midi::Tempo> const& tempochanges = file.tempochanges;
};
