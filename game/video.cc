#include "video.hh"

#include "ffmpeg.hh"
#include "log.hh"
#include "util.hh"
#include "graphic/color_trans.hh"

Video::~Video() {
	m_queue->stop();
	m_grabber.wait();
}

Video::Video(fs::path const& videoFile, double videoGap):
	m_queue(playback::video_queue(videoGap)), m_alpha(-0.5f, 1.5f) {
	m_grabber = std::async(std::launch::async, [this, file = videoFile] {
		try {
			VideoFFmpeg decoder(file, [this](playback::VideoFrame frame) {
				m_queue->push(std::move(frame));
			});
			int errors = 0;
			bool eof = false;
			for (;;) {
				auto request = m_queue->request(eof);
				if (request.action == playback::Action::Stop) return;
				eof = false;
				if (request.action == playback::Action::Seek) {
					decoder.seek(request.seconds);
					continue;
				}
				try {
					decoder.handleOneFrame();
					errors = 0;
				} catch (FFmpeg::Eof const&) {
					m_queue->push({}); // EOF marker
					SpdLogger::debug(LogSystem::FFMPEG, "File={}, done loading.", file);
					eof = true;
				} catch (std::exception const& e) {
					SpdLogger::error(LogSystem::FFMPEG, "Error={}, reading file={}.", e.what(), file);
					if (++errors > 2) {
						SpdLogger::error(LogSystem::FFMPEG, "Terminating due to multiple errors.");
						break;
					}
				}
			}
		} catch (std::exception const& e) {
			SpdLogger::error(LogSystem::FFMPEG, "Error={}, reading file={}.", e.what(), file);
		}
	});
}

void Video::prepare(double time) {
	auto frame = m_queue->take(time);
	if (frame.pixels.empty()) return;
	// Texture::load uploads synchronously. Keep the Rust buffer alive until it returns.
	Bitmap bitmap(frame.pixels.data());
	bitmap.resize(frame.width, frame.height);
	bitmap.fmt = pix::Format::RGB;
	m_texture.load(bitmap);
	m_textureTime = frame.timestamp;
}

void Video::render(Window& window, double time) {
	m_alpha.setTarget(m_queue->fade_target(time, m_textureTime));
	float alpha = static_cast<float>(clamp(m_alpha.get()));
	if (alpha == 0.0f) return;
	ColorTrans c(window, Color::alpha(alpha));
	m_texture.draw(window);
}
