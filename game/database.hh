#pragma once

#include "color.hh"
#include "controllers.hh"
#include "fs.hh"
#include "players.hh"
#include "performous-core/src/playback.rs.h"
#include "performous-core/src/scores.rs.h"
#include "songitems.hh"
#include <optional>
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
	friend class Engine;
private: // will be bypassed by above friend declaration
	// The singing and player selection screens share the final results.
	rust::Box<vocals::Singers> cur = vocals::singers();
	rust::Box<highscores::Board> scores = highscores::board();

public: // methods for database management

	/**A facade for Players::addPlayer.*/
	void addPlayer(std::string const& name, std::string const& picture = "", std::optional<PlayerId> id = std::nullopt);
	/**A facade for SongItems::addSong.*/
	void addSong(std::shared_ptr<Song> s);
	void setBroken(SongPtr const& song, bool broken) { m_songs.setBroken(song, broken); }
	void addHiscore(SongPtr const& song);
	bool reachedHiscore(SongPtr const& song) const;
	std::string scorePanel(SongPtr const& song, std::string const& dateFormat) const;
	unsigned getHiscore(SongPtr const& song) const;
	std::size_t scoreCount(SongPtr const& song) const;

private:
	fs::path m_filename;
	bool m_loadFailed = false;

	Players m_players;
	rust::Box<highscores::History> m_hiscores = highscores::history();
	SongItems m_songs;
};
