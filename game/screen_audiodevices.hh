#pragma once

#include "screen.hh"
#include "graphic/glutil.hh"
#include "performous-core/src/devices.rs.h"
#include "theme.hh"


class Audio;
class ThemeAudioDevices;

class ScreenAudioDevices: public Screen {
  public:
	ScreenAudioDevices(Game &game, std::string const& name, Audio& m_audio);

	void enter();
	void exit();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void draw();

  private:
	bool load();
	bool save(bool skip_ui_config = false);

	Audio& m_audio;
	std::unique_ptr<ThemeAudioDevices> m_theme;
	rust::Box<devices::Assignment> m_assignment = devices::assignment({}, {});
	std::unique_ptr<Texture> m_selector;
	std::unique_ptr<Texture> m_mic_icon;
	std::unique_ptr<Texture> m_pdev_icon;
};

