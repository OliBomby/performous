#include "database.hh"

#include "configuration.hh"
#include "assets.hh"
#include "fs.hh"
#include "i18n.hh"

namespace {
	unsigned short level() { return config["game/difficulty"].ui(); }
	unsigned short minimum() { return config["game/highscore_minimum"].ui(); }
}

Database::Database(fs::path const& filename): m_filename(filename), m_book(highscores::book(assets::bytes(filename.u8string()))) {
	load();
}

Database::~Database() {
	save();
}

void Database::load() {
	try {
		if (!m_songs.load(*m_book)) return;
		SpdLogger::info(LogSystem::DATABASE, "Loaded {} players, {} songs, and {} hiscores from {}.", m_book->player_count(), m_songs.size(), m_book->total_scores(), m_filename);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::DATABASE, "Error loading file={}, error={}", m_filename, e.what());
	}
}

void Database::save() {
	try {
		if (!m_book->save(m_songs.snapshot())) {
			SpdLogger::error(LogSystem::DATABASE, "Skipping save after failing to read {}.", m_filename);
			return;
		}
		SpdLogger::info(LogSystem::DATABASE, "Saved {} players, {} songs, and {} hiscores to {}.", m_book->player_count(), m_songs.size(), m_book->total_scores(), m_filename);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::DATABASE, "Error saving file={}, error={}.", m_filename, e.what());
		return;
	}
}

void Database::addSong(std::shared_ptr<Song> s) {
	m_songs.addSong(std::move(s));
}

bool Database::submit(SongPtr const& s, profiles::ScoreEntry& entry) {
	if (scores->rows().empty()) return false;
	if (!s) {
		scores->advance();
		return false;
	}
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		auto& players = m_book->players();
		if (!players.selected_id().found)
			SpdLogger::error(LogSystem::DATABASE, "Cannot find player id for player={}", std::string(players.current_name()));
		else
			SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		scores->advance();
		return reachedHiscore(s);
	}
	const bool missingTrack = scores->rows().front().track.empty();
	try {
		return m_book->submit(*scores, entry, *songid, level(), minimum());
	} catch (rust::Error const& e) {
		if (missingTrack) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
}

bool Database::reachedHiscore(SongPtr const& s) const {
	if (!s || scores->rows().empty()) return false;
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		return false;
	}
	try {
		return m_book->reached(*scores, *songid, level(), minimum());
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
}

std::string Database::scorePanel(SongPtr const& song, std::string const& dateFormat) const {
	auto id = m_songs.lookup(song);
	if (!id) return {};
	return std::string(m_book->panel(*id, level(), dateFormat, profiles::resources()));
}

unsigned Database::getHiscore(SongPtr const& s) const {
	if (!s) return 0;
	try {
		auto const songid = m_songs.getSongId(s);
		return m_book->top(songid, level());
	} catch (const std::exception& e) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->chart.info.artist, s->chart.info.title, e.what());
		throw;
	}
}

std::size_t Database::scoreCount(SongPtr const& song) const {
	return m_book->score_count(m_songs.getSongId(song), level());
}
