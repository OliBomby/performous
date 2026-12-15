#pragma once

#include "controllers.hh"
#include "performous-core/src/audio.rs.h"
#include "screen.hh"
#include "theme.hh"

class Audio;
class ThemePractice;

/// screen for practice mode
class ScreenPractice : public Screen {
  public:
	/// constructor
	ScreenPractice(Game& game, Audio& audio);
	void enter();
	void exit();
	void reloadGL();
	void manageEvent(input::Action const& event);
	void draw();

  private:
	Audio& m_audio;
	rust::Box<microphone::PracticePanel> m_panel = microphone::practice_panel();
	std::unique_ptr<ThemePractice> theme;
};
