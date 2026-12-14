#pragma once

#include "texture.hh"
#include <cstdint>
#include <thread>

namespace cv {
	// Forward declarations
	class VideoCapture;
	class VideoWriter;
}

class Webcam {
  public:
	Webcam(Window&, int cam_id = 0);
	~Webcam();

	/// Thread runs here, don't call directly
	void operator()();

	/// Is good?
	bool is_good() const { return m_capture && m_frames->running(); }
	/// When paused, does not get or render frames
	void pause(bool do_pause = true);
	/// Display frame
	void render();

	Dimensions& dimensions() { return m_texture.dimensions; }
	Dimensions const& dimensions() const { return m_texture.dimensions; }

  private:
#ifdef __clang__
	[[maybe_unused]]
#endif
	Window& m_window;
	std::unique_ptr<std::thread> m_thread;
	std::unique_ptr<cv::VideoCapture> m_capture;
	std::unique_ptr<cv::VideoWriter> m_writer;
	rust::Box<textures::Camera> m_frames = textures::camera();
	Texture m_texture;
	#ifdef USE_OPENCV
	const int m_autoDetect = 0;
	#endif
  public:
	static bool enabled() {
		#ifdef USE_OPENCV
		return true;
		#else
		return false;
		#endif
	}
};
