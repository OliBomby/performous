#include "controllers.hh"

#include "chrono.hh"
#include "xmlreader.hh"
#include "rust/cxx.h"

#include <stdexcept>
#include <string>

namespace input {
	namespace {
		std::int64_t ticks(Time t) {
			return std::chrono::duration_cast<std::chrono::nanoseconds>(t.time_since_epoch()).count();
		}
	}

	struct Controllers::Ports final : ControllerHost {
		Hardware::ptr joysticks;
		Hardware::ptr midi;

		MidiRead read_midi(std::size_t slot) noexcept override {
			return midi ? midi->read(slot) : MidiRead{};
		}

		rust::Vec<std::uint8_t> device_name(Source source) const override {
			auto& hw = source.kind == SourceType::MIDI ? midi : joysticks;
			if (!hw) throw std::runtime_error("Controller backend unavailable");
			auto name = hw->getName(static_cast<int>(source.device));
			rust::Vec<std::uint8_t> result;
			result.reserve(name.size());
			for (auto byte : name) result.push_back(static_cast<std::uint8_t>(byte));
			return result;
		}
	};

	Controllers::Controllers(): m_controls(controllers(IcuXmlDecoder{})), m_ports(std::make_unique<Ports>()) {
		m_ports->joysticks = constructJoysticks();
		m_ports->midi = constructMidi();
	}
	Controllers::~Controllers() = default;

	void Controllers::joystick(JoyEvent event, Time now) {
		m_controls->joystick(event, ticks(now), *m_ports);
	}

	void Controllers::enableEvents(bool state) { m_controls->router().enable_devices(state); }
	void Controllers::process(Time now) { m_controls->poll(ticks(now), *m_ports); }
}
