#pragma once

#include "performous-core/src/display.rs.h"

struct Color;
class Window;

struct ColorTrans {
	ColorTrans(Window&, Color const& c);
	ColorTrans(Window&, display::Matrix const& mat);
	~ColorTrans();

  private:
	Window& m_window;
};
