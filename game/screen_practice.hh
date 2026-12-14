#pragma once

#include "controllers.hh"
#include "performous-core/src/audio.rs.h"
#include "screen.hh"
#include "theme.hh"

class Audio;
class ProgressBar;
class ThemePractice;

/// screen for practice mode
class ScreenPractice : public Screen {
  public:
	/// constructor
	ScreenPractice(Game &game, std::string const& name, Audio& audio);
	void enter();
	void exit();
	void reloadGL();
	void manageEvent(input::NavEvent const& event);
	void manageEvent(SDL_Event) override {}
	void draw();

	/// draw analyzers
	void draw_analyzers();

  private:
	Audio& m_audio;
	microphone::Practice m_frame;
	std::vector<std::unique_ptr<ProgressBar>> m_vumeters;
	std::unique_ptr<ThemePractice> theme;
};
