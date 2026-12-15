#pragma once

#include <array>
#include "menu.hh"
#include "screen.hh"
#include "theme.hh"

namespace devices { struct Session; }
class ThemeIntro;
class SvgTxtTheme;

/// intro screen
class ScreenIntro : public Screen {
  public:
	/// constructor
	ScreenIntro(Game& game, devices::Session& audio);
	void enter();
	void exit();
	void reloadGL();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

  private:
	struct Painter;
	void draw_webserverNotice();
	void populateMenu();

	devices::Session& m_audio;
	std::unique_ptr<ThemeIntro> theme;
	std::array<std::unique_ptr<Texture>, 4> m_images;
	rust::Box<menus::Intro> m_intro = menus::intro();
	unsigned webserversetting = 0;
};
