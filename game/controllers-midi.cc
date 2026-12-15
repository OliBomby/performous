#ifdef USE_PORTMIDI

#include "controllers.hh"
#include "portmidi.hh"

#include <fmt/format.h>

#include <unordered_map>

namespace input {

	namespace {
		std::string portName(int id, PmDeviceInfo const* info) {
			if (!info || !info->name) return "Unknown MIDI device";
			return fmt::format("{}: {}", id, info->name);
		}

		struct Ports final : MidiHost {
			std::unordered_map<unsigned, std::unique_ptr<pm::Input>> streams;

			std::int32_t count() const noexcept override { return Pm_CountDevices(); }
			PortInfo info(std::int32_t id) const override {
				auto device = Pm_GetDeviceInfo(id);
				if (!device) return {};
				PortInfo result{bool(device->input), bool(device->opened), {}};
				auto name = portName(id, device);
				result.name.reserve(name.size());
				for (auto byte : name) result.name.push_back(static_cast<std::uint8_t>(byte));
				return result;
			}
			void open(std::int32_t id) override {
				streams.emplace(id, std::make_unique<pm::Input>(id));
			}
		};
	}

	class Midi: public Hardware {
	public:
		Midi() {
			Ports ports;
			open_midi(ports, nativeText(config["game/midi_input"].text()));
			// Preserve this platform's original PortMidi poll order.
			for (auto& [id, stream] : ports.streams) m_streams.emplace_back(id, std::move(stream));
		}
		std::string getName(int dev) const override {
			return portName(dev, Pm_GetDeviceInfo(dev));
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
