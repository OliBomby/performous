#pragma once

#include "hiscoreitem.hh"
#include "performous-core/src/database.rs.h"
#include "player.hh"
#include "songitems.hh"

#include "performous-core/src/scores.rs.h"

#include <optional>
#include <string>
#include <vector>

class Players;

class Hiscore {
public:
	void load(rust::Vec<saved::Score> scores);
	void save(saved::Records& records) const;

	/// Admission uses the configured minimum and the top 16 for this track and level.
	bool reachedHiscore(unsigned score, SongId songid, unsigned short level, std::string const& track) const;

	void addHiscore(unsigned score, const PlayerId& playerid, SongId songid, unsigned short level, std::string const& track);
	void addHiscore(HiscoreItem&&);

	using HiscoreVector = std::vector<HiscoreItem>;

	std::string panel(SongId song, Players const& players, std::string const& dateFormat) const;
	unsigned getHiscore(unsigned songid) const;
	std::vector<HiscoreItem> getHiscores(unsigned songid) const;
	std::size_t scoreCount(SongId id) const { return m_hiscore->for_song(id, currentLevel()).size(); }
	/// Sorted by descending score. A positive max yields up to max - 1 rows.
	HiscoreVector queryHiscore(std::optional<PlayerId> playerid, std::optional<SongId> songid, std::string const& track, std::optional<unsigned> max = std::nullopt) const;
	bool hasHiscore(const SongId& songid) const;
	std::size_t size() const { return m_hiscore->entries().size(); }

  private:
	rust::Box<highscores::History> m_hiscore = highscores::history();
	unsigned short currentLevel() const;
};
