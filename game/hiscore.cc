#include "hiscore.hh"

#include "configuration.hh"
#include "players.hh"
#include "util.hh"
#include "rust/cxx.h"

#include <stdexcept>

namespace {
	template <typename Indices>
	Hiscore::HiscoreVector collect(highscores::History const& history, Indices const& indices) {
		auto entries = history.entries();
		Hiscore::HiscoreVector scores;
		scores.reserve(indices.size());
		for (auto i: indices) {
			auto const& e = entries.at(i);
			scores.emplace_back(e.score, e.player, e.song, e.level,
				std::string(e.track), std::chrono::seconds(e.timestamp));
		}
		return scores;
	}
}

bool Hiscore::reachedHiscore(unsigned score, SongId songid, unsigned short level, std::string const& track) const {
	try {
		return m_hiscore->qualifies(score, songid, level, track, config["game/highscore_minimum"].ui());
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
}

void Hiscore::addHiscore(unsigned score, const PlayerId& playerid, SongId songid, unsigned short level, std::string const& track) {
	addHiscore({score, playerid, songid, level, track});
}

void Hiscore::addHiscore(HiscoreItem&& item) {
	try {
		m_hiscore->insert({item.score, item.playerid, item.songid, item.level, rust::String(item.track),
			item.unixtime.count()}, config["game/highscore_minimum"].ui());
	} catch (rust::Error const& e) {
		if (item.track.empty()) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
}

Hiscore::HiscoreVector Hiscore::queryHiscore(std::optional<PlayerId> playerid, std::optional<SongId> songid, std::string const& track, std::optional<unsigned> max) const {
	highscores::Filter filter{currentLevel(), playerid.has_value(), playerid.value_or(0),
		songid.has_value(), songid.value_or(0), max.value_or(0)};
	return collect(*m_hiscore, m_hiscore->query(filter, track));
}

std::string Hiscore::panel(SongId song, Players const& players, std::string const& dateFormat) const {
	auto entries = m_hiscore->entries();
	rust::String text;
	for (auto const& line: m_hiscore->panel(song, currentLevel())) {
		auto const& entry = entries.at(line.index);
		auto name = players.lookup(entry.player);
		auto date = entry.timestamp ? timeFormat(std::chrono::seconds(entry.timestamp), dateFormat) : std::string{};
		line.append(text, entry, fmt::format("{:>10L}", entry.score), name.has_value(), name ? rust::Str(*name) : rust::Str{}, date);
	}
	return std::string(text);
}

bool Hiscore::hasHiscore(const SongId& songid) const {
	return !m_hiscore->for_song(songid, currentLevel()).empty();
}

unsigned Hiscore::getHiscore(SongId songid) const {
	return m_hiscore->top(songid, currentLevel());
}

std::vector<HiscoreItem> Hiscore::getHiscores(SongId songid) const {
	return collect(*m_hiscore, m_hiscore->for_song(songid, currentLevel()));
}

void Hiscore::load(saved::Records const& records) {
	for (auto const& entry: records.scores)
		addHiscore({entry.score, entry.player, entry.song, entry.level, std::string(entry.track), std::chrono::seconds(entry.timestamp)});
}

void Hiscore::save(saved::Records& records) const {
	auto entries = m_hiscore->entries();
	records.scores.reserve(entries.size());
	for (auto i: m_hiscore->sorted()) {
		auto const& h = entries.at(i);
		records.scores.push_back({h.player, h.song, h.track, h.level, h.timestamp, h.score});
	}
}

unsigned short Hiscore::currentLevel() const {
	return config["game/difficulty"].ui();
}
