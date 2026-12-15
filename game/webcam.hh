#pragma once

#include "texture.hh"

class Webcam {
  public:
	Webcam(Window&, int cam_id = 0);

	/// Is good?
	bool is_good() const { return m_capture->frames().running(); }
	/// When paused, does not get or render frames
	void pause(bool do_pause = true);
	/// Display frame
	void render();

	textures::Layout& dimensions() { return m_texture.dimensions; }
	textures::Layout const& dimensions() const { return m_texture.dimensions; }

  private:
	Window& m_window;
	Texture m_texture;
	rust::Box<textures::Capture> m_capture;
  public:
	static bool enabled() {
		#ifdef USE_OPENCV
		return true;
		#else
		return false;
		#endif
	}
};
