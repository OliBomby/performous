#pragma once

#include <array>
#include "menu.hh"
#include "screen.hh"
#include "theme.hh"

class Audio;
class ThemeIntro;
class SvgTxtTheme;

/// intro screen
class ScreenIntro : public Screen {
  public:
	/// constructor
	ScreenIntro(Game &game, std::string const& name, Audio& audio);
	void enter();
	void exit();
	void reloadGL();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

  private:
	void draw_menu_options();
	void draw_webserverNotice();
	void populateMenu();
	menus::IntroItem const& current() const;
	ConfigItem* setting(menus::IntroItem const& item) const;
	std::string title(menus::IntroItem const& item) const;
	SvgTxtTheme& getTextObject(std::string const& txt);

	Audio& m_audio;
	std::unique_ptr<ThemeIntro> theme;
	std::array<std::unique_ptr<Texture>, 4> m_images;
	std::vector<ConfigItem*> m_values;
	float m_width = 0.0f;
	rust::Box<menus::Intro> m_intro = menus::intro();
	unsigned webserversetting = 0;
};
