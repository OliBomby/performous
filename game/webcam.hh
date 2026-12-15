#pragma once

namespace Webcam {
	constexpr bool enabled() {
#ifdef USE_OPENCV
		return true;
#else
		return false;
#endif
	}
}
