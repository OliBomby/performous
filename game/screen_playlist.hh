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
#include "opengl_text.hh"
#include "configuration.hh"
#include <vector>
#include "performous-core/src/browser.rs.h"

namespace devices { struct Session; }
class Database;
#include "song_fwd.hh"
class Texture;
class Backgrounds;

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
	devices::Session& m_audio;
	Songs& m_songs;
	Backgrounds& m_backgrounds;
	rust::Box<browser::CoverCache> m_covers = browser::cover_cache();
	rust::Box<menus::Popup> m_popup = menus::popup();
	std::unique_ptr<notegraph::PlaylistScreenTheme> theme;
	std::unique_ptr<Texture> m_background;
	rust::Box<playlist::List> m_viewer = playlist::list();
	std::unique_ptr<Webcam> m_cam;
};


