#pragma once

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

namespace devices { struct Session; }
class Database;
#include "song_fwd.hh"
namespace assets { struct Backgrounds; }

class ScreenPlaylist : public Screen
{
public:
	ScreenPlaylist(Game& game, devices::Session& audio, Songs& songs, assets::Backgrounds& bgs);
	void manageEvent(input::Action const& event);
	void draw();
	void enter();
	void exit();
	void reloadGL();
private:
	struct Host;
	devices::Session& m_audio;
	Songs& m_songs;
	assets::Backgrounds& m_backgrounds;
	rust::Box<playlist::Art> m_art = playlist::art();
	rust::Box<notegraph::Media> m_media = notegraph::media();
	rust::Box<playlist::List> m_viewer = playlist::list();
};


