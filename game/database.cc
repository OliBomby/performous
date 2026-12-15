#include "database.hh"

#include "configuration.hh"
#include "assets.hh"
#include "fs.hh"
#include "xmlreader.hh"

namespace {
	unsigned short level() { return config["game/difficulty"].ui(); }
	highscores::Rules rules() { return {level(), config["game/highscore_minimum"].ui()}; }
}

Database::Database(fs::path const& filename): m_filename(filename), m_book(highscores::book(assets::bytes(filename.u8string()))) {
	load();
}

Database::~Database() {
	save();
}

void Database::load() {
	try {
		if (!m_book->load(catalog::locale(), profiles::resources(), IcuXmlDecoder{})) return;
		SpdLogger::info(LogSystem::DATABASE, "Loaded {} players, {} songs, and {} hiscores from {}.", m_book->player_count(), m_songs->count(), m_book->total_scores(), m_filename);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::DATABASE, "Error loading file={}, error={}", m_filename, e.what());
	}
}

void Database::save() {
	try {
		if (!m_book->save()) {
			SpdLogger::error(LogSystem::DATABASE, "Skipping save after failing to read {}.", m_filename);
			return;
		}
		SpdLogger::info(LogSystem::DATABASE, "Saved {} players, {} songs, and {} hiscores to {}.", m_book->player_count(), m_songs->count(), m_book->total_scores(), m_filename);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::DATABASE, "Error saving file={}, error={}.", m_filename, e.what());
		return;
	}
}

bool Database::submit(SongPtr const& song, profiles::ScoreEntry& entry) {
	auto rows = scores->rows();
	bool missingTrack = !rows.empty() && rows.front().track.empty();
	try {
		return m_book->award(*scores, entry, song, catalog::locale(), rules());
	} catch (rust::Error const& e) {
		if (missingTrack) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
}

bool Database::reachedHiscore(SongPtr const& song) const {
	try { return m_book->qualifies(*scores, song, catalog::locale(), rules()); }
	catch (rust::Error const& e) { throw std::logic_error(e.what()); }
}

rust::String Database::scorePanel(SongPtr const& song, std::string const& dateFormat) const {
	return m_book->live_panel(song, catalog::locale(), level(), dateFormat, profiles::resources());
}

unsigned Database::getHiscore(SongPtr const& song) const {
	try { return m_book->live_top(song, level()); }
	catch (rust::Error const& e) { throw std::logic_error(e.what()); }
}

std::size_t Database::scoreCount(SongPtr const& song) const {
	try { return m_book->live_count(song, level()); }
	catch (rust::Error const& e) { throw std::logic_error(e.what()); }
}
