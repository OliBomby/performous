#pragma once
#include "performous-core/src/profiles.rs.h"
#include "screen.hh"
#include "theme.hh"
#include "layout_singer.hh"
#include <unordered_map>

class Song;
class Audio;
class Players;
class Texture;
class Database;
class ThemeSongs;
class LayoutSinger;

/** Player hiscore addition screen.
  Database is passed as argument, but only the players is stored
  and used everywhere.
 */
class ScreenPlayers : public Screen {
  public:
	/// constructor
	ScreenPlayers(Game &game, std::string const& name, Audio& audio, Database& database);
	void enter();
	void exit();
	void manageEvent(SDL_Event event);
	void manageEvent(input::NavEvent const& event);
	void draw();

	void setSong (std::shared_ptr<Song> song_)
	{
		m_song = song_;
	}

  private:
	Texture& cover(fs::path const& path);
  	Audio& m_audio;
	Database& m_database;
	Players& m_players;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	std::unique_ptr<ThemeSongs> theme;
	rust::Box<profiles::ScoreEntry> m_entry = profiles::score_entry();
	std::unique_ptr<Texture> m_emptyCover;
	std::unordered_map<fs::path, std::unique_ptr<Texture>, FsPathHash> m_covers;
	std::unique_ptr<LayoutSinger> m_layout_singer;
};
