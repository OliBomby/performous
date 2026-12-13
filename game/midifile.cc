#include "midifile.hh"
#include "rust/cxx.h"

namespace {
	midi::File loadMidi(fs::path const& path) {
		std::ifstream stream(path, std::ios::binary | std::ios::ate);
		stream.exceptions(std::ios::badbit | std::ios::failbit);
		auto size = static_cast<std::streamoff>(stream.tellg());
		if (size < 0) throw std::runtime_error("Invalid MIDI file length");
		std::vector<std::uint8_t> bytes(static_cast<size_t>(size));
		stream.seekg(0);
		stream.read(reinterpret_cast<char*>(bytes.data()), size);
		try {
			return midi::parse({bytes.data(), bytes.size()});
		} catch (rust::Error const& e) {
			throw std::runtime_error(e.what());
		}
	}
}

MidiFileParser::MidiFileParser(fs::path const& path): file(loadMidi(path)) {}
