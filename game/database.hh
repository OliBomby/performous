#pragma once

#include "color.hh"
#include "controllers.hh"
#include "fs.hh"
#include "players.hh"
#include "performous-core/src/playback.rs.h"
#include "performous-core/src/scores.rs.h"
#include "songitems.hh"
#include <string>

/// Persistent song IDs, profiles and high-score history.
class Database {
public:
	explicit Database(fs::path const& filename);
	~Database();

	/// Preserve the original file if any section could not be loaded.
	void load();
	void save();

	friend class ScreenHiscore;
	friend class ScreenPlayers;
	friend class ScreenSing;
	friend class ScoreWindow;
	friend class LayoutSinger;
	friend class NoteGraph;
private: // will be bypassed by above friend declaration
	// The singing and player selection screens share the final results.
	rust::Box<vocals::Singers> cur = vocals::singers();
	rust::Box<highscores::Board> scores = highscores::board();

public: // methods for database management

	catalog::SongIndex const& songIndex() const { return *m_songs; }
	void addSong(SongPtr const& song) { catalog::linkSong(*m_songs, song); }
	void setBroken(SongPtr const& song, bool broken) { catalog::markBroken(*m_songs, song, broken); }
	bool submit(SongPtr const& song, profiles::ScoreEntry& entry);
	bool reachedHiscore(SongPtr const& song) const;
	rust::String scorePanel(SongPtr const& song, std::string const& dateFormat) const;
	unsigned getHiscore(SongPtr const& song) const;
	std::size_t scoreCount(SongPtr const& song) const;

private:
	fs::path m_filename;
	rust::Box<highscores::Book> m_book;
	rust::Box<catalog::SongIndex> m_songs = m_book->song_index();
};
