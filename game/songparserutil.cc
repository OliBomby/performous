#include "songparserutil.hh"
#include "midiparser.hh"
#include "assets.hh"
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/library.rs.h"

#include <array>
#include <fmt/format.h>

namespace SongParserUtil {

	void importMetadata(Song& song, charts::Metadata& meta) {
		song.chart.info.take_metadata(meta);
		song.chart.timeline.preview = meta.preview_start;
		auto file = [&](rust::String const& name) { return absolute(fs::u8path(std::string(name)), song.path); };
		if (!meta.cover.empty()) song.cover = file(meta.cover);
		if (!meta.video.empty()) song.video = file(meta.video);
		if (!meta.background.empty()) song.background = file(meta.background);
		if (!meta.audio.empty()) song.chart.music.set_track(TrackName::BGMUSIC, assets::bytes(file(meta.audio).u8string()));
		if (!meta.instrumental.empty()) song.chart.music.set_track(TrackName::INSTRUMENTAL, assets::bytes(file(meta.instrumental).u8string()));
		if (!meta.vocals.empty()) song.chart.music.set_track(TrackName::VOCAL_LEAD, assets::bytes(file(meta.vocals).u8string()));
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
		std::array<fs::path*, 4> fields = {&song.cover, &song.background, &song.video, &song.midifilename};
		std::array<std::string, 4> names;
		std::array<library::MediaPath, 4> paths;
		for (std::size_t i = 0; i < fields.size(); ++i) {
			names[i] = fields[i]->u8string();
			paths[i].bytes = assets::bytes(names[i]);
		}
		auto files = song.chart.music.discover(assets::bytes(song.path.u8string()), {paths.data(), paths.size()});
		if (!files.scanned) return;
		std::string logMissing, logFound;
		for (auto const& asset: files.missing) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logMissing), "\n    {}{}", SpdLogger::newLineDec, path.filename());
		}
		for (auto const& asset: files.found) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logFound), "\n    {}{}", SpdLogger::newLineDec, path.filename());
			if (asset.slot < fields.size()) *fields[asset.slot] = std::move(path);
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
		if (!song.midifilename.empty()) MidiParser::parseHeader(song);
		song.chart.finish_header();
	}
}
