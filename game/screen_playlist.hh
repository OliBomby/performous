#pragma once

#include "backgrounds.hh"
#include "screen.hh"
#include "menu.hh"
#include "song.hh"
#include "performous-core/src/playlist.rs.h"
#include "controllers.hh"
#include "songs.hh"
#include "texture.hh"
#include "webcam.hh"
#include "theme.hh"
#include "configuration.hh"
#include <vector>
#include "song_covers.hh"

namespace devices { struct Session; }
class Database;
#include "song_fwd.hh"
class Texture;
class ThemePlaylistScreen;
class Backgrounds;
class ThemeInstrumentMenu;

class ScreenPlaylist : public Screen
{
public:
	ScreenPlaylist(Game& game, devices::Session& audio, Songs& songs, Backgrounds& bgs);
	void manageEvent(input::Action const& event);
	void draw();
	void enter();
	void exit();
	void reloadGL();
private:
	struct Host;
	textures::Layout m_menuDimensions{};
	devices::Session& m_audio;
	Songs& m_songs;
	Backgrounds& m_backgrounds;
	SongCovers m_covers;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;
	std::unique_ptr<ThemePlaylistScreen> theme;
	std::unique_ptr<Texture> m_background;
	rust::Box<playlist::List> m_viewer = playlist::list();
	std::unique_ptr<Webcam> m_cam;
};


