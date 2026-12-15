#pragma once

#include "menu.hh"
#include "screen.hh"
#include "opengl_text.hh"

namespace devices { struct Session; }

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
	struct Labels;
	void draw_webserverNotice();
	void populateMenu();

	devices::Session& m_audio;
	std::unique_ptr<notegraph::IntroTheme> theme;
	rust::Box<menus::Intro> m_intro = menus::intro();
	unsigned webserversetting = 0;
};
