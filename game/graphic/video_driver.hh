#pragma once

#include "performous-core/src/display.rs.h"

float getSeparation();

/// Performs a GL transform for displaying background image at far distance
display::Matrix farTransform();

namespace Constant {
	const float targetWidth = 1366.0f; // One of the most common desktop resolutions in use today.
}
