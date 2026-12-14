#include "controllers.hh"

#include <memory>
#include <vector>

namespace input {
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
		bool process(Event& event, SDL_Event const& sdlEv) override {
			SDL_JoystickID which;
			if (sdlEv.type == SDL_JOYBUTTONDOWN || sdlEv.type == SDL_JOYBUTTONUP) {
				which = sdlEv.jbutton.which;
				event.hw = sdlEv.jbutton.button;
				event.value = (sdlEv.type == SDL_JOYBUTTONDOWN ? 1.0 : 0.0);
			}
			else if (sdlEv.type == SDL_JOYAXISMOTION) {
				which = sdlEv.jaxis.which;
				event.hw = hwIsAxis.min + sdlEv.jaxis.axis;
				event.value = joystick_axis(sdlEv.jaxis.value);
			}
			else if (sdlEv.type == SDL_JOYHATMOTION) {
				which = sdlEv.jhat.which;
				event.hw = hwIsHat.min + sdlEv.jhat.hat;
				event.value = sdlEv.jhat.value;
			}
			else return false;
			event.source = SourceId(SourceType::JOYSTICK, static_cast<unsigned>(which));
			return true;
		}
		typedef std::shared_ptr<SDL_Joystick> JoyPtr;
		std::vector<JoyPtr> m_joysticks;

	};

	Hardware::ptr constructJoysticks() { return Hardware::ptr(new Joysticks()); }
}
