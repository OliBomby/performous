#include "webcam.hh"

#include "fs.hh"
#include "graphic/transform.hh"

#include <cstdint>
#include <stdexcept>

#ifdef USE_OPENCV
#include <opencv2/videoio.hpp>

namespace {
	class OpenCvSource final : public textures::FrameSource {
		cv::VideoCapture capture;
		cv::Mat image;
#ifdef SAVE_WEBCAM_VIDEO
		cv::VideoWriter writer;
#endif
	public:
		explicit OpenCvSource(std::int32_t id): capture(id) {}
		bool opened() const { return capture.isOpened(); }
		double width() const override { return capture.get(cv::CAP_PROP_FRAME_WIDTH); }
		double height() const override { return capture.get(cv::CAP_PROP_FRAME_HEIGHT); }
		void set_size(std::int32_t w, std::int32_t h) override {
			capture.set(cv::CAP_PROP_FRAME_WIDTH, w);
			capture.set(cv::CAP_PROP_FRAME_HEIGHT, h);
		}
		bool start_recording() override {
#ifdef SAVE_WEBCAM_VIDEO
			auto fps = static_cast<float>(capture.get(cv::CAP_PROP_FPS));
			auto size = cv::Size(static_cast<int>(width()), static_cast<int>(height()));
			auto file = (PathCache::getHomeDir() / "performous-webcam_out.mpg").string();
			return writer.open(file, cv::VideoWriter::fourcc('P','I','M','1'), fps > 0 ? fps : 30.0f, size);
#else
			return true;
#endif
		}
		textures::Captured read_image() override {
			capture >> image;
			if (image.empty() || image.type() != CV_8UC3)
				throw std::runtime_error("Invalid BGR webcam frame");
#ifdef SAVE_WEBCAM_VIDEO
			if (writer.isOpened()) writer << image;
#endif
			// Do not expose uninitialized padding from a strided camera image.
			if (!image.isContinuous()) image = image.clone();
			return {static_cast<unsigned>(image.cols), static_cast<unsigned>(image.rows),
				static_cast<std::size_t>(image.cols) * 3, {image.data, image.total() * 3}};
		}
	};
}
#endif

std::unique_ptr<textures::FrameSource> textures::open_device(std::int32_t id) {
#ifdef USE_OPENCV
	auto source = std::make_unique<OpenCvSource>(id);
	if (source->opened()) return source;
#else
	(void)id;
#endif
	return {};
}

Webcam::Webcam(Window& window, int cam_id):
	m_window(window), m_capture(textures::open_camera(cam_id, enabled())) {}

void Webcam::pause(bool do_pause) {
	m_capture->frames().pause(do_pause);
}

void Webcam::render() {
	auto const& frames = m_capture->frames();
	if (!frames.running()) return;
	auto frame = frames.take();
	if (frame.width) {
		Bitmap bitmap(std::move(frame));
		m_texture.load(bitmap);
		frames.recycle(std::move(bitmap.buf));
	}
	Transform trans(m_window, display::scale(-1.0f, 1.0f, 1.0f));
	m_texture.draw(m_window);
}
