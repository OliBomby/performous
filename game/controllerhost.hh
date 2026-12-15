#pragma once

#include "rust/cxx.h"
#include <cstddef>
#include <cstdint>
#include <memory>

namespace input {
	struct PortInfo;
	struct MidiStream;

	struct MidiInput {
		virtual ~MidiInput() = default;
		virtual std::uint32_t read() noexcept = 0;
	};

	// Only the SDL thread uses these handles. Transfer each opened input
	// to Rust in the platform's historical polling order.
	struct ControllerHost {
		virtual ~ControllerHost() = default;
		virtual rust::Vec<std::uint8_t> joystick_name(std::int32_t instance) const = 0;
		virtual rust::String start_midi() = 0;
		virtual std::int32_t count() const noexcept = 0;
		virtual PortInfo info(std::int32_t id) const = 0;
		virtual void open(std::int32_t id) = 0;
		virtual rust::Vec<MidiStream> inputs() = 0;
	};

	// Only custom expressions outside the portable byte regex subset.
	struct NativePattern {
		virtual ~NativePattern() = default;
		virtual bool matches(rust::Slice<std::uint8_t const> name) const = 0;
	};
	std::unique_ptr<NativePattern> compile_pattern(rust::Str expression);
}
