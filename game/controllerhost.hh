#pragma once

#include <cstddef>

namespace input {
	struct Source;
	struct DeviceInfo;
	struct MidiRead;

	// Called synchronously on the SDL thread. Device lookup happens once
	// per source, including for devices with no matching controller profile.
	struct ControllerHost {
		virtual ~ControllerHost() = default;
		virtual DeviceInfo identify(Source source) const = 0;
		virtual MidiRead read_midi(std::size_t slot) noexcept = 0;
	};
}
