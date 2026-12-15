#include "controllers.hh"

#include "chrono.hh"
#include "platform.hh"
#include "xmlreader.hh"
#include "rust/cxx.h"

#include <SDL_keyboard.h>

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

	bool Controllers::pushEvent(SDL_Event const& sdlEv, Time t) {
		if (sdlEv.type == SDL_KEYDOWN || sdlEv.type == SDL_KEYUP) {
			auto& router = m_controls->router();
			Modes modes{};
			if (router.needs_modes()) {
				modes = {true, config["game/keyboard_guitar"].b(), config["game/keyboard_keytar"].b(),
					config["game/keyboard_drumkit"].b(), config["game/keyboard_dancepad"].b()};
			}
			auto const& sym = sdlEv.key.keysym;
			return router.dispatch_key({static_cast<unsigned>(sym.scancode), sdlEv.type == SDL_KEYDOWN,
				sym.mod, Platform::defaults().modifier, ticks(t)}, modes);
		}
		return m_controls->joystick(joystickEvent(sdlEv), ticks(t), *m_ports);
	}

	bool Controllers::getNav(Action& ev) { return m_controls->router().next_action(ev); }
	std::optional<Claim> Controllers::registerDevice(Source source) {
		auto& router = m_controls->router();
		if (!router.can_claim(source.key())) return {};
		return router.claim(source);
	}
	void Controllers::enableEvents(bool state) { m_controls->router().enable_devices(state); }
	void Controllers::process(Time now) { m_controls->poll(ticks(now), *m_ports); }
}
