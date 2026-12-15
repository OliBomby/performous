#pragma once

#include "controllers.hh"
#include "performous-core/src/audio.rs.h"
#include "screen.hh"
#include "theme.hh"

namespace devices { struct Session; }
class ThemePractice;

/// screen for practice mode
class ScreenPractice : public Screen {
  public:
	/// constructor
	ScreenPractice(Game& game, devices::Session& audio);
	void enter();
	void exit();
	void reloadGL();
	void manageEvent(input::Action const& event);
	void draw();

  private:
	devices::Session& m_audio;
	rust::Box<microphone::PracticePanel> m_panel = microphone::practice_panel();
	std::unique_ptr<ThemePractice> theme;
};
