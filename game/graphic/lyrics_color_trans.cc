#include "lyrics_color_trans.hh"

#include "window.hh"

LyricColorTrans::LyricColorTrans(Window& window, Color const& fill, Color const& stroke, Color const& newFill, Color const& newStroke)
 : m_window(window) {
	auto rgba = [](Color const& c) { return std::array<float, 4>{c.r, c.g, c.b, c.a}; };
	display::LyricColors colors{rgba(fill), rgba(stroke), rgba(newFill), rgba(newStroke)};
	colors.premultiply();
	window.updateLyricHighlight(colors);
}

LyricColorTrans::~LyricColorTrans() {
	m_window.clearLyricHighlight();  // Restore the no-recolour sentinel, not the lyric colours
}
