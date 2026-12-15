#pragma once

#include "screen.hh"
#include "performous-core/src/devices.rs.h"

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
	rust::Box<devices::DeviceScreen> m_view;
};
