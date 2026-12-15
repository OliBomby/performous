#include "controllers.hh"

#include "chrono.hh"
#include "fs.hh"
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

	struct Controllers::Impl {
		rust::Box<Bindings> m_bindings = bindings();
		struct Ports final : ControllerHost {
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
		} ports;
		rust::Box<Router> m_router = router();

		Impl() {
			readControllers(PathCache::getShareDir() / "config/controllers.xml");
			readControllers(PathCache::getConfigDir() / "controllers.xml");
			ports.joysticks = constructJoysticks();
			ports.midi = constructMidi();
		}

		void readControllers(fs::path const& file) {
			if (!fs::is_regular_file(file)) {
				SpdLogger::info(LogSystem::CONTROLLERS, "File not found={}, skipping.", file);
				return;
			}
			SpdLogger::info(LogSystem::CONTROLLERS, "Parsing file={}.", file);
			Profiles profiles;
			try {
				profiles = parse_profiles(readXmlText(file));
			} catch (rust::Error const& e) {
				throw std::runtime_error(file.string() + ":" + e.what());
			}
			m_bindings->install(std::move(profiles));
		}

		void process(Time now) {
			m_router->poll(ticks(now), *m_bindings, ports);
		}

		bool pushEvent(SDL_Event const& sdlEv, Time t) {
			if (sdlEv.type == SDL_KEYDOWN || sdlEv.type == SDL_KEYUP) {
				Modes modes{};
				if (m_router->needs_modes()) {
					modes = {true, config["game/keyboard_guitar"].b(), config["game/keyboard_keytar"].b(),
						config["game/keyboard_drumkit"].b(), config["game/keyboard_dancepad"].b()};
				}
				auto const& sym = sdlEv.key.keysym;
				return m_router->dispatch_key({static_cast<unsigned>(sym.scancode), sdlEv.type == SDL_KEYDOWN,
					sym.mod, Platform::defaults().modifier, ticks(t)}, modes);
			}
			return m_router->joystick(joystickEvent(sdlEv), ticks(t), *m_bindings, ports);
		}
	};

	// External API simply wraps self (pImpl)
	Controllers::Controllers(): self(new Controllers::Impl()) {}
	Controllers::~Controllers() {}
	bool Controllers::getNav(Action& ev) { return self->m_router->next_action(ev); }
	std::optional<Claim> Controllers::registerDevice(Source source) {
		auto& router = *self->m_router;
		if (!router.can_claim(source.key())) return {};
		return router.claim(source);
	}
	void Controllers::enableEvents(bool state) { self->m_router->enable_devices(state); }
	void Controllers::process(Time now) { self->process(now); }
	bool Controllers::pushEvent(SDL_Event const& ev, Time t) { return self->pushEvent(ev, t); }
}
