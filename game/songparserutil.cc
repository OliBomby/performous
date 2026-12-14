#include "songparserutil.hh"
#include "performous-core/src/midi.rs.h"
#include "assets.hh"
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/library.rs.h"

#include <fmt/format.h>

namespace SongParserUtil {

	void importMetadata(Song& song, charts::Metadata& meta) {
		song.chart.import_metadata(assets::bytes(song.path.u8string()), meta);
	}

	void importNotes(Song const& song, VocalTrack& track, charts::Voice& voice) {
		auto result = track.import_voice(voice, {song.chart.timeline.tempos.data(), song.chart.timeline.tempos.size()});
		if (result.corrections.empty() && result.shift == 0.0f) return;
		auto msg = fmt::format("SongParser, processing song={} - {}({}).", song.chart.info.artist, song.chart.info.title, song.filename);
		for (auto const& c: result.corrections) {
			fmt::format_to(std::back_inserter(msg), "Overlapping notes=({}, {}). After changing duration, end={}, length={}",
				std::string(c.first), std::string(c.second), c.end, c.length);
			if (c.join) fmt::format_to(std::back_inserter(msg), "\n{}Resulting note too short, will combine them instead.", SpdLogger::newLineDec);
		}
		if (result.shift != 0.0f) fmt::format_to(std::back_inserter(msg),
			"\n{}Negative notes found, minimum pitch={}. Will transpose the entire song by {} octaves to compensate.",
			SpdLogger::newLineDec, voice.low - result.shift, result.shift / 12);
		SpdLogger::debug(LogSystem::SONGPARSER, msg);
	}

	void guessFiles(Song& song) {
		auto files = song.chart.discover_media(assets::bytes(song.path.u8string()));
		if (!files.scanned) return;
		std::string logMissing, logFound;
		for (auto const& asset: files.missing) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logMissing), "\n    {}{}", SpdLogger::newLineDec, path.filename());
		}
		for (auto const& asset: files.found) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logFound), "\n    {}{}", SpdLogger::newLineDec, path.filename());
		}

		if (logFound.empty() && logMissing.empty()) {
			return;
		}
		if (!logMissing.empty()) {
			logMissing.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Missing files:", song.chart.info.artist, song.chart.info.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::notice(LogSystem::SONGPARSER, logMissing);
		}
		if (!logFound.empty()) {
			logFound.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Autodetected files:", song.chart.info.artist, song.chart.info.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::debug(LogSystem::SONGPARSER, logFound);
		}
	}

	void prepareNotes(Song& song) {
		guessFiles(song);
		song.chart.timeline.prepare_tempos();
	}

	void finishHeader(Song& song) {
		guessFiles(song);
		if (!song.chart.midi.bytes.empty()) {
			auto bpm = midi::read_header(song.chart);
			SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", bpm);
		}
		song.chart.finish_header();
	}
}
