#pragma once

#include "config.hh"
#include "menu.hh"
#include "screen.hh"
#include "songs.hh"
#include "theme.hh"
#include "fs.hh"
#include "performous-core/src/library.rs.h"
#include <string>

class Audio;
class ThemeAudioDevices;

/// options dialogue
class ScreenPaths: public Screen {
  public:
	/// constructor
	ScreenPaths(Game &game, std::string const& name, Audio& audio, Songs& songs);
	void enter();
	void exit();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();
	void generateMenuFromPath(fs::path path);

  private:
	void chooseFolder(std::size_t index);
	library::Directory m_directory;
	Audio& m_audio;
	Songs& m_songs;
	std::unique_ptr<ThemeAudioDevices> m_theme;
	menus::State m_menu = menus::state();
	rust::Vec<menus::Caption> m_labels;
	textures::Layout m_menuDimensions{};
};

