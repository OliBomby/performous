#include "view_trans.hh"

#include "video_driver.hh"
#include "window.hh"
#include "performous-core/src/display.rs.h"

ViewTrans::ViewTrans(Window& window, float offsetX, float offsetY, float frac)
: m_window(window), m_old(Global::projection) {
	auto matrix = display::projection(virtH(), offsetX, offsetY, frac);
	Global::projection = glm::make_mat4(matrix.values.data());
	window.updateTransforms();
}

ViewTrans::ViewTrans(Window& window, glmath::mat4 const& m)
: m_window(window), m_old(Global::projection) {
	Global::projection = Global::projection * m;
	m_window.updateTransforms();
}

ViewTrans::~ViewTrans() {
	Global::projection = m_old;
	m_window.updateTransforms();
}
