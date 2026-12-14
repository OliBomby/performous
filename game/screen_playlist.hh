#pragma once

#include "backgrounds.hh"
#include "screen.hh"
#include "menu.hh"
#include "song.hh"
#include "animvalue.hh"
#include "playlist.hh"
#include "controllers.hh"
#include "songs.hh"
#include "texture.hh"
#include "webcam.hh"
#include "theme.hh"
#include "configuration.hh"
#include <vector>
#include "song_covers.hh"

class Audio;
class Database;
class Song;
class Texture;
class ThemePlaylistScreen;
class Backgrounds;
class ThemeInstrumentMenu;

class ScreenPlaylist : public Screen
{
public:
	ScreenPlaylist(Game &game, std::string const& name, Audio& audio, Songs& songs, Backgrounds& bgs);
	void manageEvent(input::NavEvent const& event);
	void manageEvent(SDL_Event);
	void prepare();
	void draw();
	void enter();
	void exit();
	void reloadGL();
private:
	rust::Vec<menus::Caption> m_options;
	Dimensions m_menuDimensions;
	Audio& m_audio;
	Songs& m_songs;
	void createSongListMenu();
	void showOptions();
	Backgrounds& m_backgrounds;
	SongCovers m_covers;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;
	std::unique_ptr<ThemePlaylistScreen> theme;
	std::unique_ptr<Texture> m_background;
	SvgTxtTheme& getTextObject(std::string const& txt);
	void draw_menu_options();
	bool playNext();
	rust::Box<playlist::List> m_viewer = playlist::list();
	std::unique_ptr<Webcam> m_cam;
};


