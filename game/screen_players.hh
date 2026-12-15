#pragma once
#include "performous-core/src/profiles.rs.h"
#include "screen.hh"
#include "opengl_text.hh"
#include "performous-core/src/sing.rs.h"
#include <optional>
#include <unordered_map>

#include "song_fwd.hh"
namespace devices { struct Session; }
class Texture;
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
	Texture& cover(fs::path const& path);
	devices::Session& m_audio;
	Database& m_database;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	std::unique_ptr<notegraph::SongsTheme> theme;
	rust::Box<profiles::ScoreEntry> m_entry = profiles::score_entry();
	std::unique_ptr<Texture> m_emptyCover;
	std::unordered_map<fs::path, std::unique_ptr<Texture>, FsPathHash> m_covers;
	std::optional<rust::Box<sing::PlayerScore>> m_score;
};
