#include "controllers.hh"

namespace input {
	JoyEvent joystickEvent(SDL_Event const& event) {
		switch (event.type) {
			case SDL_JOYBUTTONDOWN:
			case SDL_JOYBUTTONUP:
				return {event.type == SDL_JOYBUTTONDOWN ? JoyKind::Press : JoyKind::Release,
					event.jbutton.which, event.jbutton.button, event.jbutton.state};
			case SDL_JOYAXISMOTION:
				return {JoyKind::Axis, event.jaxis.which, event.jaxis.axis, event.jaxis.value};
			case SDL_JOYHATMOTION:
				return {JoyKind::Hat, event.jhat.which, event.jhat.hat, event.jhat.value};
			default: return {};
		}
	}

	// Preserve the native name bytes and SDL's instance lookup after hotplug.
	std::string joystickName(int instance) {
		auto joy = SDL_JoystickFromInstanceID(instance);
		auto name = joy ? SDL_JoystickName(joy) : nullptr;
		return name ? name : "Unknown joystick";
	}
}
