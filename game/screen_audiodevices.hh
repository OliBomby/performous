#pragma once

#include "screen.hh"
#include "graphic/glutil.hh"
#include "performous-core/src/devices.rs.h"
#include "opengl_text.hh"


namespace devices { struct Session; }

class ScreenAudioDevices: public Screen {
  public:
	ScreenAudioDevices(Game& game, devices::Session& m_audio);

	void enter();
	void exit();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

  private:
	struct Panel;

	devices::Session& m_audio;
	std::unique_ptr<notegraph::AudioDevicesTheme> m_theme;
	rust::Box<devices::Assignment> m_assignment = devices::assignment({}, {});
	std::unique_ptr<Texture> m_selector;
	std::unique_ptr<Texture> m_mic_icon;
	std::unique_ptr<Texture> m_pdev_icon;
};

