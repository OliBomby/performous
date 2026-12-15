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
class Backgrounds;
class Database;
#include "song_fwd.hh"
class Video;
class Webcam;

/// class for actual singing screen
class ScreenSing: public Screen {
  public:
	/// constructor
	ScreenSing(Game& game, devices::Session& audio, Database& database, Backgrounds& bgs);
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
	Backgrounds& m_backgrounds;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	std::optional<rust::Box<highscores::ScorePanel>> m_score_window;
	std::optional<notegraph::ProgressBar> m_progress;
	std::unique_ptr<Texture> m_background;
	std::unique_ptr<Video> m_video;
	std::unique_ptr<Webcam> m_cam;
	std::unique_ptr<Texture> m_pause_icon;
	std::unique_ptr<Texture> m_player_icon;
	std::unique_ptr<Texture> m_help;
	std::unique_ptr<notegraph::InstrumentMenuTheme> m_menuTheme;
	float m_menuWidth = 0.f;
	std::shared_ptr<notegraph::SingTheme> theme;
	// Existing singers keep their lyric labels through a graphics reload.
	std::shared_ptr<notegraph::SingTheme> m_vocalTheme;
	rust::Box<sing::Stage> m_stage = sing::stage();
};

