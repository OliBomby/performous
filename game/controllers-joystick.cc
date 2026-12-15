#include "controllers.hh"

#include <memory>
#include <vector>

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

	struct Joysticks: public Hardware {
		Joysticks() {
			for (int id = 0; id < SDL_NumJoysticks(); ++id) {
				JoyPtr joy(SDL_JoystickOpen(id), SDL_JoystickClose);
				if (!joy) {
					SpdLogger::warn(LogSystem::CONTROLLERS, "Joystick {} could not be opened: {}", id, SDL_GetError());
					continue;
				}
				SpdLogger::info(LogSystem::CONTROLLERS,
					"Joystick {} opened: {} ({} buttons, {} axes, {} hats, {} balls.)",
					id,
					nameOf(joy.get()),
					SDL_JoystickNumButtons(joy.get()),
					SDL_JoystickNumAxes(joy.get()),
					SDL_JoystickNumHats(joy.get()),
					SDL_JoystickNumBalls(joy.get())
				);
				m_joysticks.push_back(joy);
			}
		}
		/// Events carry the SDL instance id (not the device index, which differs after hotplug)
		std::string getName(int instanceId) const override {
			return nameOf(SDL_JoystickFromInstanceID(instanceId));
		}
		static std::string nameOf(SDL_Joystick* joy) {
			char const* name = joy ? SDL_JoystickName(joy) : nullptr;
			return name ? name : "Unknown joystick";  // SDL returns NULL for unknown devices; std::string(NULL) throws
		}
		bool process(InputEvent& event, SDL_Event const& sdlEv) override {
			return joystickEvent(sdlEv).translate(event);
		}
		typedef std::shared_ptr<SDL_Joystick> JoyPtr;
		std::vector<JoyPtr> m_joysticks;

	};

	Hardware::ptr constructJoysticks() { return Hardware::ptr(new Joysticks()); }
}
