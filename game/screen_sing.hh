#pragma once

#include "audio.hh" // for AUDIO_MAX_ANALYZERS
#include "configuration.hh"
#include "menu.hh"
#include "opengl_text.hh"
#include "progressbar.hh"
#include "scorewindow.hh"
#include "screen.hh"
#include "texture.hh"
#include "theme.hh"

#include "performous-core/src/sing.rs.h"

namespace devices { struct Session; }
class Backgrounds;
class Database;
#include "song_fwd.hh"
class ThemeInstrumentMenu;
class ThemeSing;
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
	void drawMenu();
	void prepareVoicesMenu();

	devices::Session& m_audio;
	Database& m_database;
	Backgrounds& m_backgrounds;
	std::shared_ptr<Song> m_song; /// Pointer to the current song
	std::unique_ptr<ScoreWindow> m_score_window;
	std::unique_ptr<ProgressBar> m_progress;
	std::unique_ptr<Texture> m_background;
	std::unique_ptr<Video> m_video;
	std::unique_ptr<Webcam> m_cam;
	std::unique_ptr<Texture> m_pause_icon;
	std::unique_ptr<Texture> m_player_icon;
	std::unique_ptr<Texture> m_help;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;
	textures::Layout m_menuDimensions{};
	std::shared_ptr<ThemeSing> theme;
	rust::Box<sing::Stage> m_stage = sing::stage();
};

