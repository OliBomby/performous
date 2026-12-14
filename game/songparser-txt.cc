#include "songparser-txt.hh"
#include "log.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"

using namespace SongParserUtil;

TxtSongParser::TxtSongParser(std::string content) : m_content(std::move(content)) {}

namespace {
	void importVoice(Song& song, std::string const& name, charts::Voice& voice) {
		if (voice.notes.empty()) {
			song.chart.vocals.erase(name);
			return;
		}
		SongParserUtil::importNotes(song, song.getVocalTrack(name), voice);
	}
}

void TxtSongParser::parse(Song& song) {
	unsigned line = 0;
	bool readingNotes = false;
	bool const full = song.loadStatus == Song::LoadStatus::HEADER;
	try {
		auto language = std::string_view(TranslationEngine::getIcuLocale().getLanguage());
		auto meta = charts::txt_header(m_content, line, full, language == "tr" || language == "az");
		song.chart.vocals.txt_singers(meta, full);

		if (!full) {
			importMetadata(song, meta);
			if (song.chart.info.title.empty() || song.chart.info.artist.empty()) throw SongParserException(song, "Required header fields missing", 0);
			if (!fs::exists(song.music[TrackName::BGMUSIC])) {
				song.loadStatus = Song::LoadStatus::PARSERERROR;
				SpdLogger::error(LogSystem::SONGPARSER, "TXT Parser ({}) -- Required song file is not available at path={}", song.filename, song.music[TrackName::BGMUSIC].string());
			}
			if (meta.bpm != 0.0f) song.chart.timeline.initial_bpm(meta.bpm, meta.gap);
			finishHeader(song);
			return;
		}

		guessFiles(song);
		auto body = std::string_view(m_content).substr(meta.body);
		readingNotes = true;
		auto parsed = charts::ultrastar({body.data(), body.size()}, line, meta.bpm, meta.gap, meta.relative);
		readingNotes = false;
		song.chart.timeline.tempos = std::move(parsed.tempos);
		for (auto n: parsed.short_notes)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}, line {}) -- Notes must have positive durations.", song.filename, n);
		for (auto const& warning: parsed.warnings) {
			if (!song.b0rked.empty()) song.b0rked += "\n";
			song.b0rked += std::string(warning);
			SpdLogger::notice(LogSystem::SONGPARSER, "TXT Parser ({}) -- {}.", song.filename, std::string(warning));
		}
		for (unsigned i = 0; i < parsed.skipped_breaks; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Phrase formed by a single syllable is most likely our fault, We'll skip the break.", song.filename);
		for (unsigned i = 0; i < parsed.overlaps; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Will try to fix overlap (most likely between both singers) with a linebreak.", song.filename);
		importVoice(song, TrackName::VOCAL_LEAD, parsed.lead);
		importVoice(song, DUET_P2, parsed.second);
		if (song.hasDuet()) {
			song.chart.vocals.duet();
			importVoice(song, DUET_BOTH, parsed.duet);
		}
		song.loadStatus = Song::LoadStatus::FULL;
	} catch (SongParserException const&) {
		throw;
	} catch (rust::Error const& e) {
		if (readingNotes || std::string_view(e.what()) == "Invalid txt format, should be #key:value")
			throw SongParserException(song, e.what(), line);
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	}
}
