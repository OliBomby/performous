#pragma once
#include "performous-core/src/profiles.rs.h"
#include "screen.hh"
#include "opengl_text.hh"
#include <optional>

#include "song_fwd.hh"
namespace devices { struct Session; }
class Database;

/// Enter the name for each qualifying score.
class ScreenPlayers : public Screen {
  public:
	/// constructor
	ScreenPlayers(Game& game, devices::Session& audio, Database& database);
	void enter();
	void exit();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

	void setSong (std::shared_ptr<Song> song_)
	{
		m_song = song_;
	}

  private:
	struct Host;
	devices::Session& m_audio;
	Database& m_database;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	rust::Box<profiles::ScoreEntry> m_entry = profiles::score_entry();
	std::optional<rust::Box<profiles::PlayerArt>> m_art;
};
