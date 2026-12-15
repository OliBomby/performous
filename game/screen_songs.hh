#pragma once

#include "controllers.hh"
#include "screen.hh"
#include "theme.hh"
#include "song.hh"
#include "songs.hh"
#include "video.hh"
#include "performous-core/src/playlist.rs.h"
#include "menu.hh"
#include "song_covers.hh"

namespace devices { struct Session; }
class Database;
#include "song_fwd.hh"
class Texture;
class ThemeSongs;

class Backgrounds;
class ThemeInstrumentMenu;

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
	struct Painter;
	struct Controls;
	void update();

	devices::Session& m_audio;
	Songs& m_songs;
	Database& m_database;
	std::unique_ptr<Texture> m_songbg, m_songbg_ground, m_songbg_default;
	std::unique_ptr<Video> m_video;
	std::unique_ptr<ThemeSongs> theme;
	SongPtr m_previewSong;
	std::unique_ptr<Texture> m_instrumentList;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;
	SongCovers m_covers;
	rust::Box<browser::Screen> m_picker = browser::screen();
	textures::Layout m_menuDimensions{};
};
