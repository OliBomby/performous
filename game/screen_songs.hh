#pragma once

#include "controllers.hh"
#include "screen.hh"
#include "theme.hh"
#include "song.hh"
#include "songs.hh"
#include "video.hh"
#include "playlist.hh"
#include "menu.hh"
#include "song_covers.hh"
#include "performous-core/src/playback.rs.h"
#include <optional>

class Audio;
class Database;
class Song;
class Texture;
class ThemeSongs;

class Backgrounds;
class ThemeInstrumentMenu;

/// song chooser screen
class ScreenSongs : public Screen {
public:
	/// constructor
	ScreenSongs(Game &game, std::string const& name, Audio& audio, Songs& songs, Database& database);
	void enter();
	void exit();
	void reloadGL();
	void manageEvent(SDL_Event event);
	void manageEvent(input::Action const& event);
	Songs& getSongs() const { return m_songs; }
	void prepare();
	void draw();
	void drawCovers(); ///< draw the cover browser
	void drawJukebox(); ///< draw the songbrowser in jukebox mode (fullscreen, full previews, ...)
private:
	void drawInstruments(Dimensions dim) const;
	void drawMultimedia();
	void update();
	bool addSong(); ///< Add current song to playlist. Returns true if the playlist was empty.
	void sing(); ///< Enter singing screen with current playlist.

	Audio& m_audio;
	Songs& m_songs;
	Database& m_database;
	std::unique_ptr<Texture> m_songbg, m_songbg_ground, m_songbg_default;
	std::unique_ptr<Video> m_video;
	std::unique_ptr<ThemeSongs> theme;
	SongPtr m_previewSong;
	std::optional<rust::Box<playback::Preview>> m_previewBeats;
	std::unique_ptr<Texture> m_instrumentList;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;
	SongCovers m_covers;
	rust::Box<browser::Screen> m_picker = browser::screen();
	Dimensions m_menuDimensions;
};
