#include "songparser-txt.hh"
#include "log.hh"
#include "songparserutil.hh"
#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"

using namespace SongParserUtil;

TxtSongParser::TxtSongParser(std::string content) : m_content(std::move(content)) {}

namespace {
	void importVoice(Song& song, std::string const& name, charts::Voice const& voice) {
		if (voice.notes.empty()) {
			song.eraseVocalTrack(name);
			return;
		}
		SongParserUtil::importNotes(song.getVocalTrack(name), voice);
	}
}

void TxtSongParser::parse(Song& song) {
	unsigned line = 0;
	bool readingNotes = false;
	bool const full = song.loadStatus == Song::LoadStatus::HEADER;
	try {
		auto language = std::string_view(TranslationEngine::getIcuLocale().getLanguage());
		auto meta = charts::txt_header(m_content, line, full, language == "tr" || language == "az");
		if (full) song.vocalTracks.clear();
		song.insertVocalTrack(TrackName::VOCAL_LEAD, VocalTrack(meta.first.empty() ? TrackName::VOCAL_LEAD : std::string(meta.first)));
		if (full || !meta.second.empty())
			song.insertVocalTrack(DUET_P2, VocalTrack(meta.second.empty() ? DUET_P2 : std::string(meta.second)));

		if (!full) {
			importMetadata(song, meta);
			if (song.title.empty() || song.artist.empty()) throw SongParserException(song, "Required header fields missing", 0);
			if (!fs::exists(song.music[TrackName::BGMUSIC])) {
				song.loadStatus = Song::LoadStatus::PARSERERROR;
				SpdLogger::error(LogSystem::SONGPARSER, "TXT Parser ({}) -- Required song file is not available at path={}", song.filename, song.music[TrackName::BGMUSIC].string());
			}
			if (meta.bpm != 0.0f) addBPM(song, 0, meta.bpm, meta.gap);
			finishHeader(song);
			return;
		}

		guessFiles(song);
		auto body = std::string_view(m_content).substr(meta.body);
		readingNotes = true;
		auto parsed = charts::ultrastar({body.data(), body.size()}, line, meta.bpm, meta.gap, meta.relative);
		readingNotes = false;
		song.m_bpms.clear();
		for (auto const& t: parsed.tempos)
			song.m_bpms.emplace_back(t.begin, t.tick, static_cast<float>(15.0 / t.step));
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
			auto name = song.getVocalTrack(TrackName::VOCAL_LEAD).name + " & " + song.getVocalTrack(DUET_P2).name;
			song.insertVocalTrack(DUET_BOTH, name);
			importVoice(song, DUET_BOTH, parsed.duet);
		}
		finalize(song, 0, 0, meta.gap);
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
