#pragma once

#include "config.hh"
#include "menu.hh"
#include "screen.hh"
#include "songs.hh"
#include "theme.hh"
#include "fs.hh"
#include <string>

namespace devices { struct Session; }
class ThemeAudioDevices;

/// options dialogue
class ScreenPaths: public Screen {
  public:
	/// constructor
	ScreenPaths(Game& game, devices::Session& audio, Songs& songs);
	void enter();
	void exit();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

  private:
	struct Host;
	devices::Session& m_audio;
	Songs& m_songs;
	std::unique_ptr<ThemeAudioDevices> m_theme;
	rust::Box<menus::FolderPicker> m_picker = menus::folder_picker();
};
