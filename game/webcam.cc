#include "webcam.hh"

#include "chrono.hh"
#include "fs.hh"
#include "graphic/transform.hh"
#include "log.hh"

#include <cstdint>
#include <stdexcept>
#include <thread>

#ifdef USE_OPENCV
#include <opencv2/videoio.hpp>

#else
// Dummy classes
namespace cv {
	class VideoCapture {};
	class VideoWriter {};
}
#endif

Webcam::Webcam(Window& window, int cam_id):
  m_window(window)
{
	#ifdef USE_OPENCV
	// Initialize the capture device
	m_capture.reset(new cv::VideoCapture(cam_id));
	if (!m_capture->isOpened()) {
		if (cam_id != m_autoDetect) {
			SpdLogger::warn(LogSystem::WEBCAM, "Failed opening webcam id={}. Trying autoddection...", cam_id);
			m_capture.reset(new cv::VideoCapture(m_autoDetect));
		}
		if (!m_capture->isOpened())
			throw std::runtime_error("Could not initialize webcam capturing!");
	}
	// Try to get at least VGA resolution
	if (m_capture->get(cv::CAP_PROP_FRAME_WIDTH) < 640
	  || m_capture->get(cv::CAP_PROP_FRAME_HEIGHT) < 480) {
		m_capture->set(cv::CAP_PROP_FRAME_WIDTH, 640);
		m_capture->set(cv::CAP_PROP_FRAME_HEIGHT, 480);
	}
	// Print actual values
	SpdLogger::info(LogSystem::WEBCAM, "Frame dimensions={}x{}", m_capture->get(cv::CAP_PROP_FRAME_WIDTH), m_capture->get(cv::CAP_PROP_FRAME_HEIGHT));

	// Initialize the video writer
	#ifdef SAVE_WEBCAM_VIDEO
	float fps = m_capture->get(cv::CAP_PROP_FPS);
	int framew = m_capture->get(cv::CAP_PROP_FRAME_WIDTH);
	int frameh = m_capture->get(cv::CAP_PROP_FRAME_HEIGHT);
	int codec = cv::VideoWriter::fourcc('P','I','M','1'); // MPEG-1
	std::string out_file = (PathCache::getHomeDir() / "performous-webcam_out.mpg").string();
	m_writer.reset(new cv::VideoWriter(out_file.c_str(), codec, fps > 0 ? fps : 30.0f, cv::cvSize(framew,frameh)));
	if (!m_writer->isOpened()) {
		SpdLogger::warning(LogSystem::WEBCAM, "Could not initialize saving of webcam video.");
		m_writer.reset();
	}
	#endif
	// Start thread
	m_thread.reset(new std::thread(std::ref(*this)));
	#else
	(void)cam_id; // Avoid unused warning
	#endif
}

Webcam::~Webcam() {
	m_frames->shutdown();
	#ifdef USE_OPENCV
	if (m_thread) m_thread->join();
	#endif
}

void Webcam::operator()() {
	#ifdef USE_OPENCV
	m_frames->pause(false);
	do {
		if (m_frames->running()) {
			try {
				// Get a new frame
				cv::Mat frame;
				*m_capture >> frame;
				if (frame.empty() || frame.type() != CV_8UC3)
					throw std::runtime_error("Invalid BGR webcam frame");
				if (m_writer) *m_writer << frame;
				m_frames->submit(static_cast<unsigned>(frame.cols), static_cast<unsigned>(frame.rows),
					frame.step[0], {frame.data, static_cast<std::size_t>(frame.dataend - frame.data)});
			}
			catch (std::exception const& e) { 
				SpdLogger::warning(LogSystem::WEBCAM, "Error capturing frame. Exception={}", e.what());
			}
		}
	} while (m_frames->sleep());
	#endif
}

void Webcam::pause(bool do_pause) {
	m_frames->pause(do_pause);
}

void Webcam::render() {
	#ifdef USE_OPENCV
	if (!m_capture || !m_frames->running()) return;
	auto frame = m_frames->take();
	if (frame.width) {
		Bitmap bitmap(std::move(frame));
		m_texture.load(bitmap);
		m_frames->recycle(std::move(bitmap.buf));
	}
	using namespace glmath;
	Transform trans(m_window, scale(vec3(-1.0f, 1.0f, 1.0f)));
	m_texture.draw(m_window); // Draw
	#endif
}
