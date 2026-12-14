#pragma once

#include "performous-core/src/display.rs.h"

class Window;

/// Apply a transform to current modelview stack
class Transform {
  public:
	Transform(Window&, display::Matrix const& m);
	~Transform();

  private:
	Window& m_window;
};
