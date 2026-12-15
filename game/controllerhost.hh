#pragma once

#include "rust/cxx.h"
#include <cstddef>
#include <cstdint>
#include <memory>

namespace input {
	struct Source;
	struct MidiRead;
	struct PortInfo;

	struct MidiHost {
		virtual ~MidiHost() = default;
		virtual std::int32_t count() const noexcept = 0;
		virtual PortInfo info(std::int32_t id) const = 0;
		virtual void open(std::int32_t id) = 0;
	};

	// Called synchronously on the SDL thread. Device lookup happens once
	// per source, including for devices with no matching controller profile.
	struct ControllerHost {
		virtual ~ControllerHost() = default;
		virtual rust::Vec<std::uint8_t> device_name(Source source) const = 0;
		virtual MidiRead read_midi(std::size_t slot) noexcept = 0;
	};

	// Only custom expressions outside the portable byte regex subset.
	struct NativePattern {
		virtual ~NativePattern() = default;
		virtual bool matches(rust::Slice<std::uint8_t const> name) const = 0;
	};
	std::unique_ptr<NativePattern> compile_pattern(rust::Str expression);
}
