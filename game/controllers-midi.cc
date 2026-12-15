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
			std::unordered_map<unsigned, std::unique_ptr<pm::Input>> streams;
			for (int dev = 0; dev < Pm_CountDevices(); ++dev) {
				try {
					PmDeviceInfo const* info = Pm_GetDeviceInfo(dev);
					if (!info || !info->input) continue;  // Not an input device
					if (info->opened) continue;  // Already opened
					std::string name = getName(dev);
					if (!regex_search(name, re)) continue;
					// Now actually open the device
					streams.emplace(dev, std::make_unique<pm::Input>(dev));
					SpdLogger::info(LogSystem::CONTROLLERS, "MIDI device {} opened.", name);
				} catch (std::runtime_error& e) {
					SpdLogger::warn(LogSystem::CONTROLLERS, "MIDI device error: {}.", e.what());
				}
			}
			// Preserve this platform's original PortMidi poll order.
			for (auto& [id, stream] : streams) m_streams.emplace_back(id, std::move(stream));
		}
		std::string getName(int dev) const override {
			PmDeviceInfo const* info = Pm_GetDeviceInfo(dev);
			if (!info || !info->name) return "Unknown MIDI device";
			return fmt::format("{}: {}", dev, info->name);
		}
		MidiRead read(std::size_t slot) noexcept override {
			if (slot >= m_streams.size()) return {};
			auto& [device, stream] = m_streams[slot];
			PmEvent ev;
			auto message = Pm_Read(*stream, &ev, 1) == 1 ? static_cast<std::uint32_t>(ev.message) : 0u;
			return {true, device, message};
		}
	private:
		pm::Initialize m_init;
		std::vector<std::pair<unsigned, std::unique_ptr<pm::Input>>> m_streams;
	};

	Hardware::ptr constructMidi() { return std::make_unique<Midi>(); }
	bool Hardware::midiEnabled() { return true; }
}

#else

#include "controllers.hh"

namespace input {
	Hardware::ptr constructMidi() { return Hardware::ptr(); }
	bool Hardware::midiEnabled() { return false; }
}

#endif
