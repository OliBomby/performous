#include "video.hh"

#include "ffmpeg.hh"
#include "log.hh"
#include "util.hh"
#include "graphic/color_trans.hh"

Video::Video(fs::path const& videoFile, double videoGap):
	m_reader(playback::video_reader(std::make_unique<FFmpeg>(videoFile), videoGap)), m_alpha(-0.5f, 1.5f) {}

void Video::prepare(double time) {
	auto frame = m_reader->frames().take(time);
	if (frame.pixels.empty()) return;
	// Texture::load uploads synchronously. Keep the Rust buffer alive until it returns.
	Bitmap bitmap(frame.pixels.data());
	bitmap.resize(frame.width, frame.height);
	bitmap.fmt = pix::Format::RGB;
	m_texture.load(bitmap);
	m_textureTime = frame.timestamp;
}

void Video::render(Window& window, double time) {
	m_alpha.setTarget(m_reader->frames().fade_target(time, m_textureTime));
	float alpha = static_cast<float>(clamp(m_alpha.get()));
	if (alpha == 0.0f) return;
	ColorTrans c(window, Color::alpha(alpha));
	m_texture.draw(window);
}
