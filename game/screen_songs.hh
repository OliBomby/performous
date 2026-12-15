#pragma once

#include "controllers.hh"
#include "screen.hh"
#include "opengl_text.hh"
#include "song.hh"
#include "songs.hh"
#include "video.hh"
#include "performous-core/src/playlist.rs.h"
#include "menu.hh"
#include "performous-core/src/browser.rs.h"

namespace devices { struct Session; }
class Database;
#include "song_fwd.hh"
class Texture;

class Backgrounds;

/// song chooser screen
class ScreenSongs : public Screen {
public:
	/// constructor
	ScreenSongs(Game& game, devices::Session& audio, Songs& songs, Database& database);
	void enter();
	void exit();
	void reloadGL();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	Songs& getSongs() const { return m_songs; }
	void prepare();
	void draw();
private:
	struct Host;
	struct Controls;
	void update();

	devices::Session& m_audio;
	Songs& m_songs;
	Database& m_database;
	std::unique_ptr<Texture> m_songbg;
	std::unique_ptr<Video> m_video;
	SongPtr m_previewSong;
	rust::Box<browser::BrowserArt> m_art = browser::browser_art();
	rust::Box<browser::Screen> m_picker = browser::screen();
};
