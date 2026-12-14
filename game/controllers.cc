#include "controllers.hh"

#include "chrono.hh"
#include "fs.hh"
#include "platform.hh"
#include "xmlreader.hh"
#include "rust/cxx.h"

#include <fmt/format.h>
#include <SDL_joystick.h>
#include <SDL_keyboard.h>

#include <iterator>
#include <map>
#include <regex>
#include <stdexcept>
#include <string>

namespace input {
	std::string SourceId::toString() const {
		switch (type) {
			case SourceType::NONE: return "(None)";
			case SourceType::KEYBOARD: return fmt::format("(Keyboard {}, instrument {})", device, channel);
			case SourceType::JOYSTICK: return fmt::format("(Joystick {})", device);
			case SourceType::MIDI: return fmt::format("(MIDI device {}, channel {})", device, channel);
			case SourceType::N: break;
		}
		throw std::logic_error("Unknown SOURCETYPE in controllers.cc SourceId operator<<");
	}
	std::string Event::toString() const {
		std::string ret{source.toString().append(" ")};
		// Print hw button info if the event is not assigned to a function, otherwise print assignments
		if (button == ButtonId::GENERIC_UNASSIGNED) {
			if (hwIsAxis.matches(hw)) {
				fmt::format_to(std::back_inserter(ret), "axis hw={} value={}", hw - hwIsAxis.min, value);
			}
			else if (hwIsHat.matches(hw)) {
				std::string dir;
				unsigned val = static_cast<unsigned>(value);
				if (val & SDL_HAT_UP) dir.append("up");
				if (val & SDL_HAT_DOWN) dir.append("down");
				if (val & SDL_HAT_LEFT) dir.append("left");
				if (val & SDL_HAT_RIGHT) dir.append("right");
				fmt::format_to(std::back_inserter(ret), fmt::runtime("hat hw={} {}"), hw - hwIsHat.min, dir.empty() ? "centered" : dir);
			}
			else {
				fmt::format_to(std::back_inserter(ret), "button hw={} {}", hw, value);
			}
		}
		else {
			auto label = button_debug(devType, to_underlying(button.id));
			if (label.empty()) throw std::logic_error("Invalid Button value in controllers.cc buttonDebug");
			// The original mapped-event diagnostic prints the hardware number.
			fmt::format_to(std::back_inserter(ret), "{} value={}", std::string_view(label.data(), label.size()), hw);
		}
		return ret;
	}

	namespace {
		Source sourceOf(SourceId id) {
			return {id.type, id.device, id.channel};
		}

		SourceId sourceOf(Source id) {
			return {id.kind, id.device, id.channel};
		}

		std::int64_t ticks(Time t) {
			return std::chrono::duration_cast<std::chrono::nanoseconds>(t.time_since_epoch()).count();
		}

		Time timestamp(std::int64_t ns) {
			return Time(std::chrono::duration_cast<Clock::duration>(std::chrono::nanoseconds(ns)));
		}

		InputEvent toInput(Event const& ev) {
			return {sourceOf(ev.source), ev.devType, ev.hw, to_underlying(ev.button.id), ev.nav, ev.value, ticks(ev.time)};
		}

		Event fromInput(InputEvent const& ev) {
			Event event;
			event.source = sourceOf(ev.source);
			event.devType = ev.device;
			event.hw = ev.hw;
			event.button = ButtonId(ev.button);
			event.nav = ev.nav;
			event.value = ev.value;
			event.time = timestamp(ev.time);
			return event;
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

		bool getNav(NavEvent& ev) {
			Action action{};
			if (!m_router->next_action(action)) return false;
			ev.source = sourceOf(action.source);
			ev.devType = action.device;
			ev.button = action.button;
			ev.menu = action.menu;
			ev.time = timestamp(action.time);
			ev.repeat = action.repeat;
			return true;
		}

		std::optional<Device> registerDevice(SourceId const& source) {
			if (!m_router->can_claim(source)) return {};
			auto claim = m_router->claim(sourceOf(source));
			return Device(sourceOf(claim.source), claim.device, std::move(claim.events));
		}

		void enableEvents(bool state) {
			m_router->enable_devices(state);
		}

		void process(Time now) {
			for (auto& typehw: m_hw) {
				while (true) {
					Event event;
					event.time = now;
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
				auto key = m_router->key_event({static_cast<unsigned>(sym.scancode), sdlEv.type == SDL_KEYDOWN,
					sym.mod, static_cast<std::uint16_t>(Platform::shortcutModifier()), ticks(t)}, modes);
				if (!key.message.empty())
					SpdLogger::info(LogSystem::CONTROLLERS, "Keyboard mode change: {}.", std::string(key.message));
				if (key.changed) logInput(key.event);
				return key.event.button != to_underlying(ButtonId::GENERIC_UNASSIGNED);
			}
			for (auto& typehw: m_hw) {
				Event event;
				event.time = t;
				if (typehw.second->process(event, sdlEv)) { pushHWEvent(event); return true; }
			}
			return false;
		}

		void assign(SourceId source) {
			auto name = m_hw.at(source.type)->getName(static_cast<int>(source.device));
			std::vector<std::size_t> matches;
			for (auto const& [index, filter]: m_nativeFilters) {
				if (std::regex_search(name, filter)) matches.push_back(index);
			}
			auto result = m_bindings->assign(sourceOf(source),
				{reinterpret_cast<std::uint8_t const*>(name.data()), name.size()},
				{matches.data(), matches.size()});
			if (result.found) {
				SpdLogger::info(LogSystem::CONTROLLERS, "Controller {} assigned as: {}.", static_cast<unsigned>(source), std::string(result.name));
			} else {
				SpdLogger::warn(LogSystem::CONTROLLERS, "Controller {} {} not found in controllers.xml. Please report a bug if this is a game controller.", name, static_cast<unsigned>(source));
			}
		}

		void pushHWEvent(Event const& event) {
			auto input = toInput(event);
			auto batch = m_router->route_device(input, *m_bindings);
			if (batch.state == SourceState::Unknown) {
				assign(event.source);
				batch = m_router->route_device(input, *m_bindings);
			}
			if (batch.state == SourceState::Missing) return;
			for (std::size_t i = 0; i < batch.count; ++i) logInput(batch.events[i]);
			if (!batch.mapped) SpdLogger::warn(LogSystem::CONTROLLERS, "Controller event {} not mapped.", event);
			else if (batch.count == 0) SpdLogger::info(LogSystem::CONTROLLERS, "Controller event {} ignored.", event);
		}

		static void logInput(InputEvent const& input) {
			auto ev = fromInput(input);
			SpdLogger::info(LogSystem::CONTROLLERS, "Processing controller event {}.", ev);
		}
	};

	// External API simply wraps self (pImpl)
	Controllers::Controllers(): self(new Controllers::Impl()) {}
	Controllers::~Controllers() {}
	bool Controllers::getNav(NavEvent& ev) { return self->getNav(ev); }
	std::optional<Device> Controllers::registerDevice(SourceId const& source) { return self->registerDevice(source); }
	void Controllers::enableEvents(bool state) { self->enableEvents(state); }
	void Controllers::process(Time now) { self->process(now); }
	bool Controllers::pushEvent(SDL_Event const& ev, Time t) { return self->pushEvent(ev, t); }

	bool Device::getEvent(Event& ev) {
		InputEvent input{};
		if (!m_events->pop(input)) return false;
		ev = fromInput(input);
		return true;
	}

	void Device::pushEvent(Event const& ev) {
		m_events->push(toInput(ev));
	}
}

template <>
struct fmt::formatter<input::SourceId>: formatter<std::string_view> {
	template <typename FormatContext>
	auto format(const input::SourceId& id, FormatContext& ctx) const {
		return formatter<std::string_view>::format(id.toString(), ctx);
	}
};

template <>
struct fmt::formatter<input::Event>: formatter<std::string_view> {
	template <typename FormatContext>
	auto format(const input::Event& ev, FormatContext& ctx) const {
		return formatter<std::string_view>::format(ev.toString(), ctx);
	}
};