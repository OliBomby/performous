#pragma once

#include <optional>

#include "audio.hh" // for AUDIO_MAX_ANALYZERS
#include "configuration.hh"
#include "menu.hh"
#include "opengl_text.hh"
#include "performous-core/src/scores.rs.h"
#include "screen.hh"
#include "texture.hh"

#include "performous-core/src/sing.rs.h"

namespace devices { struct Session; }
namespace assets { struct Backgrounds; }
class Database;
#include "song_fwd.hh"

/// class for actual singing screen
class ScreenSing: public Screen {
  public:
	/// constructor
	ScreenSing(Game& game, devices::Session& audio, Database& database, assets::Backgrounds& bgs);
	void enter();
	void exit();
	void reloadGL();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void prepare();
	void draw();

	void setupVocals();

	void setSong (std::shared_ptr<Song> song_)
	{
		m_song = song_;
	}

  private:
	struct Host;
	void grade();
	void createPauseMenu();
	void prepareVoicesMenu();

	devices::Session& m_audio;
	Database& m_database;
	assets::Backgrounds& m_backgrounds;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	std::optional<rust::Box<highscores::ScorePanel>> m_score_window;
	rust::Box<notegraph::Media> m_media = notegraph::media();
	rust::Box<sing::Stage> m_stage = sing::stage();
};

