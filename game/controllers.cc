#include "controllers.hh"

#include "chrono.hh"
#include "fs.hh"
#include "platform.hh"
#include "xmlreader.hh"
#include "rust/cxx.h"

#include <SDL_joystick.h>
#include <SDL_keyboard.h>

#include <map>
#include <regex>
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
		std::map<std::size_t, std::regex> m_nativeFilters;
		std::map<SourceType, Hardware::ptr> m_hw;
		rust::Box<Router> m_router = router();

		Impl() {
			readControllers(PathCache::getShareDir() / "config/controllers.xml");
			readControllers(PathCache::getConfigDir() / "controllers.xml");
			m_hw[SourceType::JOYSTICK] = constructJoysticks();
			if (Hardware::midiEnabled()) m_hw[SourceType::MIDI] = constructMidi();
		}

		void readControllers(fs::path const& file) {
			if (!fs::is_regular_file(file)) {
				SpdLogger::info(LogSystem::CONTROLLERS, "File not found={}, skipping.", file);
				return;
			}
			SpdLogger::info(LogSystem::CONTROLLERS, "Parsing file={}.", file);
			try {
				auto profiles = parse_profiles(readXmlText(file));
				for (auto const& warning: profiles.warnings)
					SpdLogger::warn(LogSystem::CONTROLLERS, "{}", std::string(warning));
				for (auto& profile: profiles.definitions) {
					std::string name(profile.name), description(profile.description);
					auto pattern = profile.pattern;
					bool hasRegex = profile.has_regex;
					auto def = m_bindings->define(std::move(profile));
					if (def.native) {
						std::regex filter;
						if (hasRegex) filter = std::string(pattern);
						m_nativeFilters.insert_or_assign(def.index, std::move(filter));
					} else if (def.replaced) {
						m_nativeFilters.erase(def.index);
					}
					SpdLogger::info(LogSystem::CONTROLLERS, "{} definition: {}: {}.",
						def.replaced ? "Overriding" : "Controller", name, description);
				}
			} catch (rust::Error const& e) {
				throw std::runtime_error(file.string() + ":" + e.what());
			}
		}

		void process(Time now) {
			for (auto& typehw: m_hw) {
				while (true) {
					InputEvent event{};
					event.time = ticks(now);
					if (!typehw.second->process(event)) break;
					pushHWEvent(event);
				}
			}
			m_router->process(ticks(now));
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
			for (auto& typehw: m_hw) {
				InputEvent event{};
				event.time = ticks(t);
				if (typehw.second->process(event, sdlEv)) { pushHWEvent(event); return true; }
			}
			return false;
		}

		void pushHWEvent(InputEvent const& input) {
			if (m_router->dispatch_device(input, *m_bindings)) return;
			auto const& source = input.source;
			auto name = m_hw.at(source.kind)->getName(static_cast<int>(source.device));
			std::vector<std::size_t> matches;
			for (auto const& [index, filter]: m_nativeFilters) {
				if (std::regex_search(name, filter)) matches.push_back(index);
			}
			m_router->identify_device(input, *m_bindings,
				{reinterpret_cast<std::uint8_t const*>(name.data()), name.size()},
				{matches.data(), matches.size()});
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
