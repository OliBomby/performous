#include "database.hh"

#include "configuration.hh"
#include "xmlreader.hh"
#include "fs.hh"
#include "i18n.hh"

#include "util.hh"

namespace {
	unsigned short level() { return config["game/difficulty"].ui(); }
	unsigned short minimum() { return config["game/highscore_minimum"].ui(); }
}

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
		m_hiscores->restore(std::move(records.scores), minimum());
		SpdLogger::info(LogSystem::DATABASE, "Loaded {} players, {} songs, and {} hiscores from {}.", m_players.count(), m_songs.size(), m_hiscores->entries().size(), m_filename);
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
		records.scores = m_hiscores->saved_scores();
		auto path = m_filename.u8string();
		records.save({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()});
		SpdLogger::info(LogSystem::DATABASE, "Saved {} players, {} songs, and {} hiscores to {}.", m_players.count(), m_songs.size(), m_hiscores->entries().size(), m_filename);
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

void Database::addHiscore(SongPtr const& s) {
	auto rows = scores->rows();
	if (!s || rows.empty()) return;
	auto maybe_playerid = m_players.lookup(m_players.current().name);
	if (!maybe_playerid.has_value()) {
		SpdLogger::error(LogSystem::DATABASE, "Cannot find player id for player={}", m_players.current().name);
		return;
	}
	auto playerid = maybe_playerid.value();
	auto const& result = rows.front();
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		return;
	}
	auto difficulty = level();
	try {
		result.record(*m_hiscores, playerid, *songid, difficulty, minimum());
	} catch (rust::Error const& e) {
		if (result.track.empty()) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
	SpdLogger::info(LogSystem::DATABASE, "Added new hiscore. Score={} on track={} for song id={}, on level={}", result.score, std::string(result.track), *songid, difficulty);
}

bool Database::reachedHiscore(SongPtr const& s) const {
	auto rows = scores->rows();
	if (!s || rows.empty()) return false;
	auto const& result = rows.front();
	const auto songid = m_songs.lookup(s);
	if (!songid) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}", s->chart.info.artist, s->chart.info.title);
		return false;
	}
	try {
		return result.eligible(*m_hiscores, *songid, level(), minimum());
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
}

std::string Database::scorePanel(SongPtr const& song, std::string const& dateFormat) const {
	auto id = m_songs.lookup(song);
	if (!id) return {};
	auto entries = m_hiscores->entries();
	rust::String text;
	for (auto const& line: m_hiscores->panel(*id, level())) {
		auto const& entry = entries.at(line.index);
		auto name = m_players.lookup(entry.player);
		auto date = entry.timestamp ? timeFormat(std::chrono::seconds(entry.timestamp), dateFormat) : std::string{};
		line.append(text, entry, fmt::format("{:>10L}", entry.score), name.has_value(), name ? rust::Str(*name) : rust::Str{}, date);
	}
	return std::string(text);
}

unsigned Database::getHiscore(SongPtr const& s) const {
	if (!s) return 0;
	try {
		auto const songid = m_songs.getSongId(s);
		return m_hiscores->top(songid, level());
	} catch (const std::exception& e) {
		SpdLogger::error(LogSystem::DATABASE, "Invalid song ID for song: artist={}, title={}, error={}", s->chart.info.artist, s->chart.info.title, e.what());
		throw;
	}
}

std::size_t Database::scoreCount(SongPtr const& song) const {
	return m_hiscores->for_song(m_songs.getSongId(song), level()).size();
}
