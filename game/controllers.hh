#pragma once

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
	std::unique_ptr<ControllerHost> ports();
	rust::Box<ControllerState> openControllers();
#ifdef USE_PORTMIDI
	inline constexpr bool midiEnabled = true;
#else
	inline constexpr bool midiEnabled = false;
#endif
}
