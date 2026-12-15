#pragma once

#include "chrono.hh"
#include "configuration.hh"
#include "log.hh"
#include "util.hh"

#include <climits>
#include <cstdint>
#include "performous-core/src/input.rs.h"
#include <iostream>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

namespace input {
	enum class ButtonId : unsigned {
		// Button constants for each DevType
		#define DEFINE_BUTTON(devtype, button, num, nav) devtype##_##button = num,
		#include "controllers-buttons.ii"
	};

	rust::Box<ControllerState> openControllers();
#ifdef USE_PORTMIDI
	inline constexpr bool midiEnabled = true;
#else
	inline constexpr bool midiEnabled = false;
#endif
}
