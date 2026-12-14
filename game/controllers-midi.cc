#ifdef USE_PORTMIDI

#include "controllers.hh"
#include "fs.hh"
#include "portmidi.hh"

#include <fmt/format.h>

#include <regex>
#include <unordered_map>

namespace input {

	class Midi: public Hardware {
	public:
		Midi() {
			std::regex re(config["game/midi_input"].s());
			for (int dev = 0; dev < Pm_CountDevices(); ++dev) {
				try {
					PmDeviceInfo const* info = Pm_GetDeviceInfo(dev);
					if (!info || !info->input) continue;  // Not an input device
					if (info->opened) continue;  // Already opened
					std::string name = getName(dev);
					if (!regex_search(name, re)) continue;
					// Now actually open the device
					m_streams.emplace(dev, std::unique_ptr<pm::Input>(new pm::Input(dev)));
					SpdLogger::info(LogSystem::CONTROLLERS, "MIDI device {} opened.", name);
				} catch (std::runtime_error& e) {
					SpdLogger::warn(LogSystem::CONTROLLERS, "MIDI device error: {}.", e.what());
				}
			}
		}
		std::string getName(int dev) const override {
			PmDeviceInfo const* info = Pm_GetDeviceInfo(dev);
			if (!info || !info->name) return "Unknown MIDI device";
			return fmt::format("{}: {}", dev, info->name);
		}
		bool process(Event& event) override {
			PmEvent ev;
			for (auto it = m_streams.begin(); it != m_streams.end();++it) {
				if (Pm_Read(*it->second, &ev, 1) != 1) continue;
				auto note = midi_note(static_cast<std::uint32_t>(ev.message));
				if (!note.channel) continue;
				SpdLogger::info(LogSystem::CONTROLLERS, "MIDI note ON/OFF event: ch={}, note={}, vel={}", note.channel, note.note, note.velocity);
				event.value = note.value;
				event.source = SourceId(SourceType::MIDI, it->first, note.channel);
				event.hw = note.note;
				return true;
			}
			return false;
		}
	private:
		pm::Initialize m_init;
		std::unordered_map<unsigned, std::unique_ptr<pm::Input>> m_streams;
	};

	Hardware::ptr constructMidi() { return Hardware::ptr(new Midi()); }
	bool Hardware::midiEnabled() { return true; }
}

#else

#include "controllers.hh"

namespace input {
	Hardware::ptr constructMidi() { return Hardware::ptr(); }
	bool Hardware::midiEnabled() { return false; }
}

#endif
