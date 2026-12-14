#include "color_trans.hh"

#include "../color.hh"
#include "window.hh"

ColorTrans::ColorTrans(Window& window, display::Matrix const& mat)
: m_window(window) {
	if (window.m_transforms.push(display::Layer::Color, mat)) window.updateColor();
}

ColorTrans::ColorTrans(Window& window, Color const& c)
 : m_window(window) {
	if (window.m_transforms.tint(c.r, c.g, c.b, c.a)) window.updateColor();
}

ColorTrans::~ColorTrans() {
	if (m_window.m_transforms.pop(display::Layer::Color)) m_window.updateColor();
}
