#pragma once

#include "chrono.hh"
#include "configuration.hh"
#include "log.hh"
#include "util.hh"

#include <SDL_events.h>

#include <climits>
#include <cstdint>
#include "performous-core/src/input.rs.h"
#include <iostream>
#include <memory>
#include <optional>
#include <stdexcept>
#include <utility>
#include <vector>

namespace input {
	enum class ButtonId : unsigned {
		// Button constants for each DevType
		#define DEFINE_BUTTON(devtype, button, num, nav) devtype##_##button = num,
		#include "controllers-buttons.ii"
	};

	/// The main controller class that contains everything
	class Controllers {
	public:
		Controllers(const Controllers&) = delete;
  		const Controllers& operator=(const Controllers&) = delete;
		Controllers();
		~Controllers();
		/// Return true and a nav event if there are any in queue. Otherwise return false.
		bool getNav(Action& ev);
		/// Enable or disable instrument delivery. Queued events are preserved.
		void enableEvents(bool state);
		/// Adopt a specific orphan device (for receiving Events).
		std::optional<Claim> registerDevice(Source source);
		/// Internally poll for new events. The current time is passed for reference.
		void process(Time now);
		/// Push an SDL event for processing. Returns true if the event was taken (recognized and accepted).
		bool pushEvent(SDL_Event const& sdlEv, Time now);
	private:
		struct Ports;
		rust::Box<ControllerState> m_controls;
		std::unique_ptr<Ports> m_ports;
	};

	/// Base class for different types of hardware backends.
	class Hardware {
	public:
		Hardware(const Hardware&) = delete;
  		const Hardware& operator=(const Hardware&) = delete;
		static bool midiEnabled();
		Hardware() {}
		virtual ~Hardware() {}
		/// Get the name of a specific device of this type
		virtual std::string getName(int) const { return std::string(); }
		virtual MidiRead read(std::size_t) noexcept { return {}; }
		using ptr = std::unique_ptr<Hardware>;
	};
	
	JoyEvent joystickEvent(SDL_Event const& event);
	Hardware::ptr constructJoysticks();
	Hardware::ptr constructMidi();
}
