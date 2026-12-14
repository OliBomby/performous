#include "songparser-txt.hh"
#include "log.hh"
#include "assets.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"

using namespace SongParserUtil;

TxtSongParser::TxtSongParser(std::string content) : m_content(std::move(content)) {}

void TxtSongParser::parse(Song& song) {
	unsigned line = 0;
	bool readingNotes = false;
	bool const full = song.chart.status == library::LoadStatus::Header;
	try {
		auto language = std::string_view(TranslationEngine::getIcuLocale().getLanguage());
		auto meta = song.chart.read_txt_header(m_content, assets::bytes(song.path.u8string()), line, language == "tr" || language == "az");
		if (!full) {
			auto audio = assets::path(song.chart.music.backing_audio());
			if (!fs::exists(audio)) {
				song.chart.status = library::LoadStatus::ParserError;
				SpdLogger::error(LogSystem::SONGPARSER, "TXT Parser ({}) -- Required song file is not available at path={}", song.filename, audio.string());
			}
			if (meta.bpm != 0.0f) song.chart.timeline.initial_bpm(meta.bpm, meta.gap);
			finishHeader(song);
			return;
		}

		guessFiles(song);
		readingNotes = true;
		auto parsed = song.chart.read_txt_notes(m_content, meta, line);
		readingNotes = false;
		for (auto n: parsed.short_notes)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}, line {}) -- Notes must have positive durations.", song.filename, n);
		for (auto const& warning: parsed.warnings) {
			SpdLogger::notice(LogSystem::SONGPARSER, "TXT Parser ({}) -- {}.", song.filename, warning);
		}
		for (unsigned i = 0; i < parsed.skipped_breaks; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Phrase formed by a single syllable is most likely our fault, We'll skip the break.", song.filename);
		for (unsigned i = 0; i < parsed.overlaps; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Will try to fix overlap (most likely between both singers) with a linebreak.", song.filename);
		importVocals(song, [&](auto& changes) { song.chart.install_lyrics(std::move(parsed), changes); });
	} catch (SongParserException const&) {
		throw;
	} catch (rust::Error const& e) {
		if (std::string_view(e.what()) == "Required header fields missing")
			throw SongParserException(song, e.what(), 0);
		if (readingNotes || std::string_view(e.what()) == "Invalid txt format, should be #key:value")
			throw SongParserException(song, e.what(), line);
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), line, false);
	}
}
