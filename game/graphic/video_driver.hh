#pragma once

#include "glmath.hh"

float getSeparation();

/// Performs a GL transform for displaying background image at far distance
glmath::mat4 farTransform();

namespace Constant {
	const float targetWidth = 1366.0f; // One of the most common desktop resolutions in use today.
}
