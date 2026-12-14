#include "controllers.hh"
#include "platform.hh"

namespace input {
	namespace {
		bool enableInstruments = false;

		class KeyboardHardware final: public Hardware {
			rust::Box<Keyboard> state = keyboard();
		public:
			bool process(Event& event, SDL_Event const& sdlEv) override {
				if (sdlEv.type != SDL_KEYDOWN && sdlEv.type != SDL_KEYUP) return false;
				Modes modes{};
				if (state->idle() && enableInstruments) {
					modes = {true, config["game/keyboard_guitar"].b(), config["game/keyboard_keytar"].b(),
						config["game/keyboard_drumkit"].b(), config["game/keyboard_dancepad"].b()};
				}

				auto const& sym = sdlEv.key.keysym;
				bool down = sdlEv.type == SDL_KEYDOWN;
				auto key = state->key(sym.scancode, down, sym.mod, Platform::shortcutModifier(), modes);
				if (!key.message.empty())
					SpdLogger::info(LogSystem::CONTROLLERS, "Keyboard mode change: {}.", std::string(key.message));
				event.button = ButtonId(key.button);
				if (event.button == ButtonId::GENERIC_UNASSIGNED) return false;
				event.devType = key.device;
				event.source = SourceId(SourceType::KEYBOARD, 0, to_underlying(key.device));
				event.hw = sym.scancode;
				event.value = down ? 1.0 : 0.0;
				return true;
			}
		};
	}

	void Hardware::enableKeyboardInstruments(bool state) { enableInstruments = state; }
	Hardware::ptr constructKeyboard() { return std::make_shared<KeyboardHardware>(); }
}
