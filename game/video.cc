#include "video.hh"

#include "configuration.hh"
#include "graphic/color_trans.hh"

static std::uint8_t videoLevels(unsigned width) {
	return textures::video_levels(width, screenW(), config["graphic/stereo3d"].b());
}

Video::Video(library::Chart const& chart):
	m_reader(playback::chart_video(chart)) {}

void Video::prepare(double time) {
	auto frame = m_reader->frames().take(time);
	if (frame.pixels.empty()) return;
	m_texture.load(frame, false, videoLevels(frame.width));
	m_reader->uploaded(std::move(frame));
}

void Video::render(Window& window, double time) {
	float alpha = m_reader->opacity(time);
	if (alpha == 0.0f) return;
	m_texture.ensureLevels(videoLevels(static_cast<unsigned>(m_texture.width())));
	ColorTrans c(window, Color::alpha(alpha));
	m_texture.draw(window);
}
