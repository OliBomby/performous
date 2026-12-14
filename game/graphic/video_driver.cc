#include "video_driver.hh"
#include "configuration.hh"
#include "performous-core/src/display.rs.h"

float getSeparation() {
	return display::separation(config["graphic/stereo3d"].b(), config["graphic/stereo3dseparation"].f());
}

glmath::mat4 farTransform() {
	auto matrix = display::background(getSeparation());
	return glm::make_mat4(matrix.values.data());
}
