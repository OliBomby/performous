#pragma once

#include "color.hh"
#include "controllers.hh"
#include "fs.hh"
#include "hiscore.hh"
#include "players.hh"
#include "performous-core/src/playback.rs.h"
#include "performous-core/src/scores.rs.h"
#include "songitems.hh"
#include <optional>
#include <string>
#include <ostream>

/**Access to a database for performous which holds
  Player-, Hiscore-, Song-, Track- and (in future)
  Partydata.

  This is a facade for Players, Hiscore and SongItems.

  Will be initialized at the very beginning of
  the program.

  The current lists (Players and scores) are used
  to pass the information which players have won
  to the ScoreScreen and then to the players window.
 */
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
	/**A facade for Hiscore::addHiscore.
	 The ids will be looked up first by using the songs and current players data.
	 */
	void addHiscore(std::shared_ptr<Song> s);

public: // methods for database queries
	/**A facade for Hiscore::reachedHiscore.
	  Queries if the current player with current score has reached a new hiscore
	  for the song s.
	 */
	bool reachedHiscore(std::shared_ptr<Song> s) const;

	std::string scorePanel(SongPtr const& song, std::string const& dateFormat) const;

	bool hasHiscore(Song const& s) const;
	unsigned getHiscore(Song const& s) const;
	unsigned getHiscore(SongPtr const& s) const;
	std::vector<HiscoreItem> getHiscores(SongPtr const& s) const;
	std::size_t scoreCount(SongPtr const& song) const { return m_hiscores.scoreCount(m_songs.getSongId(song)); }
	bool noPlayers() const;

private:
	fs::path m_filename;
	bool m_loadFailed = false;

	Players m_players;
	Hiscore m_hiscores;
	SongItems m_songs;
};
