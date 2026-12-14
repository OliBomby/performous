#include "video.hh"

#include "log.hh"
#include "util.hh"
#include "graphic/color_trans.hh"

static rust::Box<playback::VideoReader> openVideo(fs::path const& file, double gap) {
	auto name = file.u8string();
	return playback::video_reader({reinterpret_cast<std::uint8_t const*>(name.data()), name.size()}, gap);
}

Video::Video(fs::path const& videoFile, double videoGap):
	m_reader(openVideo(videoFile, videoGap)), m_alpha(-0.5f, 1.5f) {}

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
