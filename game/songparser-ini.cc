#include "songparser-ini.hh"

#include "assets.hh"
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/midi.rs.h"
#include "rust/cxx.h"
#include "songparserutil.hh"
#include "unicode.hh"

#include <algorithm>
#include <fmt/format.h>
#include <stdexcept>

using namespace SongParserUtil;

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
			auto summary = vocal.import_voice(voice, {song.chart.timeline.tempos.data(), song.chart.timeline.tempos.size()});
			reportCorrection(song, summary, voice.low);
		} catch (rust::Error const& e) {
			throw SongParserException(song, e.what());
		}
		song.chart.vocals.insert(std::move(vocal));
	}

	void importMidi(Song& song) {
		auto notes = midi::read_notes(song.chart);
		for (auto const& track: notes.file.tracks)
			addVocals(song, notes.file, track, std::string(track.name));
		auto reversed = notes.finish_instruments(song.chart);
		if (reversed > 0)
			SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", reversed, assets::path(song.chart.midi).string());
		for (auto const& section: notes.file.sections) {
			auto name = UnicodeUtil::toTitle(rawText(section.name));
			std::replace(name.begin(), name.end(), '_', ' ');
			song.chart.timeline.sections.push_back({section.begin, rust::String(name)});
		}
	}
}

IniSongParser::IniSongParser(std::string content) : m_content(std::move(content)) {}

void IniSongParser::parse(Song& song) {
	try {
		if (song.chart.status == library::LoadStatus::Header) {
			prepareNotes(song);
			importMidi(song);
			song.chart.status = library::LoadStatus::Full;
		} else {
			song.chart.read_ini(m_content, assets::bytes(song.path.u8string()), m_linenum);
			finishHeader(song);
		}
	}
	catch (SongParserException&) {
		throw;
	}
	catch (std::exception& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), m_linenum, false);
	}
}
