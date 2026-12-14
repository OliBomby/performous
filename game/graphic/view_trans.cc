#include "view_trans.hh"

#include "window.hh"
#include "performous-core/src/display.rs.h"

ViewTrans::ViewTrans(Window& window, float offsetX, float offsetY, float frac)
: m_window(window) {
	auto matrix = display::projection(virtH(), offsetX, offsetY, frac);
	window.m_transforms.push(display::Layer::Frustum, matrix);
	window.updateTransforms();
}

ViewTrans::ViewTrans(Window& window, display::Matrix const& m)
: m_window(window) {
	window.m_transforms.push(display::Layer::Projection, m);
	m_window.updateTransforms();
}

ViewTrans::~ViewTrans() {
	m_window.m_transforms.pop(display::Layer::Projection);
	m_window.updateTransforms();
}
