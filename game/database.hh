#pragma once

#include "controllers.hh"
#include "fs.hh"
#include "players.hh"
#include "performous-core/src/playback.rs.h"
#include "performous-core/src/scores.rs.h"
#include "song.hh"
#include <string>

/// Persistent song IDs, profiles and high-score history.
class Database {
public:
	explicit Database(fs::path const& filename);

	void save() { m_data->save(); }
	catalog::SongIndex const& songIndex() const { return m_data->index(); }
	void addSong(SongPtr const& song) { songIndex().link(song, chartLocale()); }
	void setBroken(SongPtr const& song, bool broken) { songIndex().set_broken(song, broken); }
	bool submit(SongPtr const& song, profiles::ScoreEntry& entry);
	bool reachedHiscore(SongPtr const& song) const;
	highscores::Book const& book() const { return m_data->history(); }

private:
	friend class ScreenPanels;
	friend class ScreenSing;
	rust::Box<highscores::Store> m_data;
};
