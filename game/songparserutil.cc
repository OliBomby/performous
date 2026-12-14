#include "songparserutil.hh"
#include "midiparser.hh"
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/library.rs.h"

#include <array>
#include <fmt/format.h>

namespace SongParserUtil {

	void importMetadata(Song& song, charts::Metadata const& meta) {
		song.title = std::string(meta.title);
		song.artist = std::string(meta.artist);
		song.edition = std::string(meta.edition);
		song.genre = std::string(meta.genre);
		song.creator = std::string(meta.creator);
		song.language = std::string(meta.language);
		song.providedBy = std::string(meta.provider);
		song.comment = std::string(meta.comment);
		song.tags = std::string(meta.tags);
		song.year = meta.year;
		song.start = meta.start;
		song.end = meta.end;
		song.videoGap = meta.video_gap;
		song.timeline.preview = meta.preview_start;
		auto file = [&](rust::String const& name) { return absolute(fs::u8path(std::string(name)), song.path); };
		if (!meta.cover.empty()) song.cover = file(meta.cover);
		if (!meta.video.empty()) song.video = file(meta.video);
		if (!meta.background.empty()) song.background = file(meta.background);
		if (!meta.audio.empty()) song.music[TrackName::BGMUSIC] = file(meta.audio);
		if (!meta.instrumental.empty()) song.music[TrackName::INSTRUMENTAL] = file(meta.instrumental);
		if (!meta.vocals.empty()) song.music[TrackName::VOCAL_LEAD] = file(meta.vocals);
	}

	void importNotes(Song const& song, VocalTrack& track, charts::Voice& voice) {
		std::vector<charts::Tempo> tempos;
		tempos.reserve(song.m_bpms.size());
		for (auto const& t: song.m_bpms) tempos.push_back({t.ts, t.begin, t.step});
		auto result = voice.normalize({tempos.data(), tempos.size()});
		track.noteMin = voice.low;
		track.noteMax = voice.high;
		track.beginTime = result.begin;
		track.endTime = result.end;
		track.m_scoreFactor = result.factor;
		track.notes.clear();
		track.notes.reserve(voice.notes.size());
		for (auto const& syllable: voice.notes) {
			auto& n = track.notes.emplace_back();
			n.type = static_cast<Note::Type>(syllable.kind);
			n.begin = syllable.begin;
			n.end = syllable.end;
			n.note = syllable.pitch;
			n.notePrev = syllable.previous;
			n.syllable = std::string(syllable.text);
		}
		if (result.corrections.empty() && result.shift == 0.0f) return;
		auto msg = fmt::format("SongParser, processing song={} - {}({}).", song.artist, song.title, song.filename);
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

	void initialBPM(Song& song, float bpm, double gap) {
		auto tempo = charts::initial_tempo(bpm, gap);
		if (!song.m_bpms.empty()) song.m_bpms.pop_back();
		song.m_bpms.emplace_back(tempo.begin, tempo.tick, bpm);
	}

	void guessFiles(Song& song) {
		using namespace TrackName;
		std::array<fs::path*, 17> fields = {
			&song.cover, &song.background, &song.video, &song.midifilename,
			&song.music[PREVIEW], &song.music[GUITAR], &song.music[BASS], &song.music[DRUMS],
			&song.music[DRUMS_SNARE], &song.music[DRUMS_CYMBALS], &song.music[DRUMS_TOMS],
			&song.music[KEYBOARD], &song.music[GUITAR_COOP], &song.music[GUITAR_RHYTHM],
			&song.music[VOCAL_LEAD], &song.music[VOCAL_BACKING], &song.music[BGMUSIC]
		};
		auto bytes = [](std::string const& s) {
			return rust::Slice<std::uint8_t const>(reinterpret_cast<std::uint8_t const*>(s.data()), s.size());
		};
		std::array<std::string, 17> names;
		std::array<library::MediaPath, 17> paths;
		for (std::size_t i = 0; i < fields.size(); ++i) {
			names[i] = fields[i]->u8string();
			paths[i].bytes = bytes(names[i]);
		}
		auto files = library::discover(bytes(song.path.u8string()), {paths.data(), paths.size()});
		if (!files.scanned) return;
		std::string logMissing, logFound;
		for (auto slot: files.missing)
			fmt::format_to(std::back_inserter(logMissing), "\n    {}{}", SpdLogger::newLineDec, fields.at(slot)->filename());
		for (auto const& asset: files.found) {
			auto& field = *fields.at(asset.slot);
			field = fs::u8path(std::string(reinterpret_cast<char const*>(asset.file.data()), asset.file.size()));
			fmt::format_to(std::back_inserter(logFound), "\n    {}{}", SpdLogger::newLineDec, field.filename());
		}
		// The audio backend does not play preview tracks yet.
		song.music[PREVIEW].clear();

		if (logFound.empty() && logMissing.empty()) {
			return;
		}
		if (!logMissing.empty()) {
			logMissing.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Missing files:", song.artist, song.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::notice(LogSystem::SONGPARSER, logMissing);
		}
		if (!logFound.empty()) {
			logFound.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Autodetected files:", song.artist, song.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::debug(LogSystem::SONGPARSER, logFound);
		}
	}

	void prepareNotes(Song& song) {
		guessFiles(song);
		if (!song.m_bpms.empty()) {
			double gap = song.m_bpms.front().begin;
			float bpm = static_cast<float>(15.0 / song.m_bpms.front().step);
			song.m_bpms.clear();
			initialBPM(song, bpm, gap);
		}
	}

	void finishHeader(Song& song) {
		guessFiles(song);
		if (!song.midifilename.empty()) MidiParser::parseHeader(song);
		if (song.loadStatus != Song::LoadStatus::PARSERERROR) song.loadStatus = Song::LoadStatus::HEADER;
	}
}
