#pragma once

#include "performous-core/src/display.rs.h"

class Window;

class ViewTrans {
  public:
	/// Apply a translation on top of current viewport translation
	ViewTrans(Window&, display::Matrix const& m);
	/// Apply a subviewport with different perspective projection
	ViewTrans(Window&, float offsetX = 0.0f, float offsetY = 0.0f, float frac = 1.0f);
	~ViewTrans();

 private:
	Window& m_window;
};
