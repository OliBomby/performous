#include "video_driver.hh"
#include "configuration.hh"

float getSeparation() {
	return display::separation(config["graphic/stereo3d"].b(), config["graphic/stereo3dseparation"].f());
}

display::Matrix farTransform() {
	return display::background(getSeparation());
}
