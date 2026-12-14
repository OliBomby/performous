#include "video.hh"

#include "configuration.hh"
#include "graphic/color_trans.hh"

static std::uint8_t videoLevels(unsigned width) {
	return textures::video_levels(width, screenW(), config["graphic/stereo3d"].b());
}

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
	m_texture.load(bitmap, false, videoLevels(bitmap.width));
	m_reader->uploaded(std::move(bitmap).release(0));
}

void Video::render(Window& window, double time) {
	float alpha = m_reader->opacity(time);
	if (alpha == 0.0f) return;
	m_texture.ensureLevels(videoLevels(static_cast<unsigned>(m_texture.width())));
	ColorTrans c(window, Color::alpha(alpha));
	m_texture.draw(window);
}
