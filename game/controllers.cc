#include "controllers.hh"

#include "chrono.hh"
#include "xmlreader.hh"
#include "rust/cxx.h"

#include <SDL_joystick.h>
#include <stdexcept>
#include <string>

namespace input {
	namespace {
		std::int64_t ticks(Time t) {
			return std::chrono::duration_cast<std::chrono::nanoseconds>(t.time_since_epoch()).count();
		}
	}

	struct Controllers::Ports final : ControllerHost {
		Hardware::ptr midi;

		MidiRead read_midi(std::size_t slot) noexcept override {
			return midi ? midi->read(slot) : MidiRead{};
		}

		rust::Vec<std::uint8_t> device_name(Source source) const override {
			auto id = static_cast<int>(source.device);
			std::string name;
			if (source.kind == SourceType::MIDI) {
				if (!midi) throw std::runtime_error("Controller backend unavailable");
				name = midi->getName(id);
			} else {
				// Look up the instance ID after hotplug and keep the raw profile bytes.
				auto joy = SDL_JoystickFromInstanceID(id);
				auto label = joy ? SDL_JoystickName(joy) : nullptr;
				name = label ? label : "Unknown joystick";
			}
			rust::Vec<std::uint8_t> result;
			result.reserve(name.size());
			for (auto byte : name) result.push_back(static_cast<std::uint8_t>(byte));
			return result;
		}
	};

	Controllers::Controllers(): m_controls(controllers(IcuXmlDecoder{})), m_ports(std::make_unique<Ports>()) {
		m_ports->midi = constructMidi();
	}
	Controllers::~Controllers() = default;

	ControllerHost const& Controllers::ports() const { return *m_ports; }

	void Controllers::enableEvents(bool state) { m_controls->router().enable_devices(state); }
	void Controllers::process(Time now) { m_controls->poll(ticks(now), *m_ports); }
}
