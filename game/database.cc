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
		m_players.load(records);
		m_songs.load(records);
		m_hiscores.load(records);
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

Players const& Database::getPlayers() const {
	return m_players;
}

void Database::addSong(std::shared_ptr<Song> s) {
	m_songs.addSong(s);
}

void Database::addHiscore(std::shared_ptr<Song> s) {
	if (!s || scores.empty()) return;
	auto maybe_playerid = m_players.lookup(m_players.current().name);
	if (!maybe_playerid.has_value()) {
		SpdLogger::error(LogSystem::DATABASE, "Cannot find player id for player={}", m_players.current().name);
		return;
	}
	auto playerid = maybe_playerid.value();
	unsigned score = scores.front().score;
	std::string track = scores.front().track;
	const auto songid = m_songs.lookup(s);
	if(!songid.has_value()) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->artist, s->title);
		return;
	}
	unsigned short level = config["game/difficulty"].ui();
	m_hiscores.addHiscore(score, playerid, songid.value(), level, track);
	SpdLogger::info(LogSystem::DATABASE, "Added new hiscore. Score={} on track={} for song id={}, on level={}", score, track, songid.value(), level);
}

bool Database::reachedHiscore(std::shared_ptr<Song> s) const {
	if (!s || scores.empty()) return false;
	unsigned score = scores.front().score;
	const auto track = scores.front().track;
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->artist, s->title);
		return false;
	}
	unsigned short level = config["game/difficulty"].ui();
	return m_hiscores.reachedHiscore(score, songid.value(), level, track);
}

std::vector<HiscoreItem> Database::queryPerSongHiscore(std::shared_ptr<Song> s, std::string const& track) const {
	auto const maybe_songid = m_songs.lookup(s);

	if (!maybe_songid) {
		return {}; // song not yet in database.
	}

	auto const songid = maybe_songid.value();

	return m_hiscores.queryHiscore(std::nullopt, songid, track, std::nullopt);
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
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->artist, s->title, e.what());
		throw;
	}
}

std::vector<HiscoreItem> Database::getHiscores(SongPtr const& s) const {
	if (!s) return {};
	try {
		auto const songid = m_songs.getSongId(s);

		return m_hiscores.getHiscores(songid);
	} catch (const std::exception& e) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->artist, s->title, e.what());
		throw;
	}
}

