#include "progressbar.hh"

ProgressBar::ProgressBar(fs::path const& bg, fs::path const& bar, Mode mode, float begin, float end, bool sliding):
  m_bg(bg), m_bar(bar), m_gauge{mode, begin, end, sliding}, dimensions(m_bg.dimensions)
{}

void ProgressBar::draw(Window& window, float value, bool ready) {
	m_bg.draw(window, dimensions);
	// While the song length is unknown, the original NaN geometry produced
	// no foreground fragments. A zero value still draws the sliding end cap.
	if (ready) {
		auto fill = m_gauge.fill(value, dimensions.w(), dimensions.h());
		auto dim = dimensions;
		dim.move(fill.x, fill.y);
		m_bar.drawCropped(window, dim, {fill.uv.left, fill.uv.top, fill.uv.right, fill.uv.bottom});
	}
	// Reset dimensions due to async image loading
	dimensions = m_bg.dimensions;
}
