#include "midifile.hh"
#include "rust/cxx.h"

namespace {
	midi::File loadMidi(fs::path const& path) {
		auto filename = path.u8string();
		try {
			return midi::load({reinterpret_cast<std::uint8_t const*>(filename.data()), filename.size()});
		} catch (rust::Error const& e) {
			throw std::runtime_error(e.what());
		}
	}
}

MidiFileParser::MidiFileParser(fs::path const& path): file(loadMidi(path)) {}
