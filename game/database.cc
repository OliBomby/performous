#include "database.hh"

#include "configuration.hh"
#include "xmlreader.hh"
#include "fs.hh"
#include "i18n.hh"

#include <iostream>

Database::Database(fs::path const& filename): m_filename(filename) {
	load();
}

Database::~Database() {
	save();
}

void Database::load() {
	try {
		if (!exists(m_filename)) return;
		auto records = saved::decode(readXmlText(m_filename));
		m_players.load(std::move(records.players));
		m_songs.load(records);
		m_hiscores.load(std::move(records.scores));
		SpdLogger::info(LogSystem::DATABASE, "Loaded {} players, {} songs, and {} hiscores from {}.", m_players.count(), m_songs.size(), m_hiscores.size(), m_filename);
	} catch (std::exception const& e) {
		m_loadFailed = true;
		SpdLogger::error(LogSystem::DATABASE, "Error loading file={}, error={}", m_filename, e.what());
	}
}

void Database::save() {
	if (m_loadFailed) {
		SpdLogger::error(LogSystem::DATABASE, "Skipping save after failing to read {}.", m_filename);
		return;
	}
	try {
		saved::Records records;
		m_players.save(records);
		m_songs.save(records);
		m_hiscores.save(records);
		auto path = m_filename.u8string();
		records.save({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()});
		SpdLogger::info(LogSystem::DATABASE, "Saved {} players, {} songs, and {} hiscores to {}.", m_players.count(), m_songs.size(), m_hiscores.size(), m_filename);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::DATABASE, "Error saving file={}, error={}.", m_filename, e.what());
		return;
	}
}

void Database::addPlayer(std::string const& name, std::string const& picture, std::optional<PlayerId> id) {
	m_players.addPlayer(name, picture, id);
}

void Database::addSong(std::shared_ptr<Song> s) {
	m_songs.addSong(s);
}

void Database::addHiscore(std::shared_ptr<Song> s) {
	if (!s || scores->rows().empty()) return;
	auto maybe_playerid = m_players.lookup(m_players.current().name);
	if (!maybe_playerid.has_value()) {
		SpdLogger::error(LogSystem::DATABASE, "Cannot find player id for player={}", m_players.current().name);
		return;
	}
	auto playerid = maybe_playerid.value();
	auto const& result = scores->rows().front();
	unsigned score = result.score;
	std::string track(result.track);
	const auto songid = m_songs.lookup(s);
	if(!songid.has_value()) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		return;
	}
	unsigned short level = config["game/difficulty"].ui();
	m_hiscores.addHiscore(score, playerid, songid.value(), level, track);
	SpdLogger::info(LogSystem::DATABASE, "Added new hiscore. Score={} on track={} for song id={}, on level={}", score, track, songid.value(), level);
}

bool Database::reachedHiscore(std::shared_ptr<Song> s) const {
	if (!s || scores->rows().empty()) return false;
	auto const& result = scores->rows().front();
	unsigned score = result.score;
	std::string track(result.track);
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		return false;
	}
	unsigned short level = config["game/difficulty"].ui();
	return m_hiscores.reachedHiscore(score, songid.value(), level, track);
}

std::string Database::scorePanel(SongPtr const& song, std::string const& dateFormat) const {
	auto id = m_songs.lookup(song);
	return id ? m_hiscores.panel(*id, m_players, dateFormat) : std::string{};
}

bool Database::hasHiscore(Song const& s) const {
	try {
		return m_hiscores.hasHiscore(m_songs.lookup(s).value());
	} catch (const std::exception&) {
		return false;
	}
}

unsigned Database::getHiscore(Song const& s) const {
	try {
		const auto songid = m_songs.lookup(s);
		return m_hiscores.getHiscore(songid.value());
	} catch (const std::exception&) {
		return 0;
	}
}

unsigned Database::getHiscore(SongPtr const& s) const {
	if (!s) return 0;
	try {
		auto const songid = m_songs.getSongId(s);

		return m_hiscores.getHiscore(songid);
	} catch (const std::exception& e) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->chart.info.artist, s->chart.info.title, e.what());
		throw;
	}
}

std::vector<HiscoreItem> Database::getHiscores(SongPtr const& s) const {
	if (!s) return {};
	try {
		auto const songid = m_songs.getSongId(s);

		return m_hiscores.getHiscores(songid);
	} catch (const std::exception& e) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->chart.info.artist, s->chart.info.title, e.what());
		throw;
	}
}

