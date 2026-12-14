#include "controllers.hh"

#include "chrono.hh"
#include "fs.hh"
#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"
#include "unicode.hh"

#include <fmt/format.h>
#include <SDL_joystick.h>
#include <SDL_keyboard.h>

#include <iterator>
#include <map>
#include <regex>
#include <stdexcept>
#include <string>

namespace input {
	std::string buttonDebug(DevType type, Button b) {
		#define DEFINE_BUTTON(dt, btn, num, nav) if ((DevType::dt == DevType::GENERIC || type == DevType::dt) && b == ButtonId::dt##_##btn) \
		  return #dt " " #btn " (NavButton::" #nav ")";
		#include "controllers-buttons.ii"
		throw std::logic_error("Invalid Button value in controllers.cc buttonDebug");
	}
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
			fmt::format_to(std::back_inserter(ret), "{} value={}", buttonDebug(devType, button), hw, value);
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

		struct Definition {
			Profile profile;
			// Preserve std::regex's ECMAScript grammar for existing custom profiles.
			std::regex filter;
		};
	}

	struct Controllers::Impl {
		std::map<std::string, Definition> m_controllerDefs;
		std::map<SourceId, Profile const*> m_assignments;
		std::map<SourceType, Hardware::ptr> m_hw;
		std::map<SourceId, DevicePtr> m_orphans;
		std::map<SourceId, std::weak_ptr<Device>> m_devices;
		rust::Box<Router> m_router = router();
		bool m_eventsEnabled = false;

		Impl() {
			readControllers(PathCache::getShareDir() / "config/controllers.xml");
			readControllers(PathCache::getConfigDir() / "controllers.xml");
			m_hw[SourceType::KEYBOARD] = constructKeyboard();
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
				fs::ifstream stream(file, std::ios::binary);
				std::string raw(std::istreambuf_iterator<char>{stream}, {});
				if (!stream) throw std::runtime_error("File cannot be read: " + file.string());
				auto encoding = charts::xml_encoding({reinterpret_cast<std::uint8_t const*>(raw.data()), raw.size()});
				std::string converted;
				if (!encoding.empty()) Converter(std::string(encoding)).convertToUTF16(raw).toUTF8String(converted);
				auto profiles = parse_profiles(encoding.empty() ? raw : converted);
				for (auto const& warning: profiles.warnings)
					SpdLogger::warn(LogSystem::CONTROLLERS, "{}", std::string(warning));
				for (auto& profile: profiles.definitions) {
					std::string name(profile.name);
					std::regex filter;
					if (profile.has_regex) filter = std::string(profile.pattern);
					SpdLogger::info(LogSystem::CONTROLLERS, "{} definition: {}: {}.",
						m_controllerDefs.count(name) ? "Overriding" : "Controller", name, std::string(profile.description));
					m_controllerDefs.insert_or_assign(name, Definition{std::move(profile), std::move(filter)});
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

		DevicePtr registerDevice(SourceId const& source) {
			auto it = m_orphans.find(source);
			if (it == m_orphans.end()) return {};
			DevicePtr ret = it->second;
			m_orphans.erase(it);
			return ret;
		}

		void enableEvents(bool state) {
			m_eventsEnabled = state;
			Hardware::enableKeyboardInstruments(state);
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
			for (auto& typehw: m_hw) {
				Event event;
				event.time = t;
				if (typehw.second->process(event, sdlEv)) { pushHWEvent(event); return true; }
			}
			return false;
		}

		Profile const* assign(SourceId source) {
			auto [it, inserted] = m_assignments.emplace(source, nullptr);
			if (!inserted) return it->second;
			auto name = m_hw.at(source.type)->getName(static_cast<int>(source.device));
			for (auto const& [id, def]: m_controllerDefs) {
				if (def.profile.matches(sourceOf(source)) && std::regex_search(name, def.filter)) {
					SpdLogger::info(LogSystem::CONTROLLERS, "Controller {} assigned as: {}.", static_cast<unsigned>(source), id);
					it->second = &def.profile;
					return it->second;
				}
			}
			SpdLogger::warn(LogSystem::CONTROLLERS, "Controller {} {} not found in controllers.xml. Please report a bug if this is a game controller.", name, static_cast<unsigned>(source));
			return nullptr;
		}

		void pushHWEvent(Event const& event) {
			auto input = toInput(event);
			if (event.source.isKeyboard()) {
				if (m_router->direct(input)) dispatch(input);
				return;
			}
			auto profile = assign(event.source);
			if (!profile) return;
			auto batch = m_router->route(input, *profile);
			for (std::size_t i = 0; i < batch.count; ++i) dispatch(batch.events[i]);
			if (!batch.mapped) SpdLogger::warn(LogSystem::CONTROLLERS, "Controller event {} not mapped.", event);
			else if (batch.count == 0) SpdLogger::info(LogSystem::CONTROLLERS, "Controller event {} ignored.", event);
		}

		void dispatch(InputEvent const& input) {
			auto ev = fromInput(input);
			SpdLogger::info(LogSystem::CONTROLLERS, "Processing controller event {}.", ev);
			if (!m_eventsEnabled) return;
			auto& weak = m_devices[ev.source];
			DevicePtr ptr = weak.lock();
			if (!ptr) {
				ptr = std::make_shared<Device>(ev.source, ev.devType);
				m_orphans[ev.source] = ptr;
				weak = ptr;
			}
			ptr->pushEvent(ev);
		}
	};

	// External API simply wraps self (pImpl)
	Controllers::Controllers(): self(new Controllers::Impl()) {}
	Controllers::~Controllers() {}
	bool Controllers::getNav(NavEvent& ev) { return self->getNav(ev); }
	DevicePtr Controllers::registerDevice(SourceId const& source) { return self->registerDevice(source); }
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