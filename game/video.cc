#include "video.hh"

#include "graphic/color_trans.hh"

static rust::Box<playback::VideoReader> openVideo(fs::path const& file, double gap) {
	auto name = file.u8string();
	return playback::video_reader({reinterpret_cast<std::uint8_t const*>(name.data()), name.size()}, gap);
}

Video::Video(fs::path const& videoFile, double videoGap):
	m_reader(openVideo(videoFile, videoGap)) {}

void Video::prepare(double time) {
	auto frame = m_reader->frames().take(time);
	if (frame.pixels.empty()) return;
	Bitmap bitmap(std::move(frame));
	m_texture.load(bitmap);
	m_reader->uploaded(std::move(bitmap).release(0));
}

void Video::render(Window& window, double time) {
	float alpha = m_reader->opacity(time);
	if (alpha == 0.0f) return;
	ColorTrans c(window, Color::alpha(alpha));
	m_texture.draw(window);
}
