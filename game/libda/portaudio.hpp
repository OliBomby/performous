#pragma once

/**
 * @file portaudio.hpp OOP / RAII wrappers & utilities for PortAudio library.
 */

#include "performous-core/src/devices.rs.h"
#include "../log.hh"
#include "../platform.hh"
#include "../unicode.hh"

#include <fmt/format.h>
#include <portaudio.h>

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <future>
#include <iostream>
#include <list>
#include <set>
#include <stdexcept>
#include <vector>

#define PORTAUDIO_CHECKED(func, args) portaudio::internal::check(func args, #func)

namespace portaudio {

	namespace internal {
		inline void check(PaError code, char const* func) {
			if (code != paNoError) throw std::runtime_error(std::string(func) + " failed: " + Pa_GetErrorText(code));
		}
	}

	devices::Discovery const& apis() noexcept;

}
