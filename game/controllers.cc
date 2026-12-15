#include "controllers.hh"
#include "xmlreader.hh"

#include <SDL_joystick.h>
#include <unordered_map>
#ifdef USE_PORTMIDI
#include <portmidi.h>
#endif

namespace input {
	namespace {
		rust::Vec<std::uint8_t> bytes(char const* name) {
			rust::Vec<std::uint8_t> result;
			if (name) for (; *name; ++name) result.push_back(static_cast<std::uint8_t>(*name));
			return result;
		}

#ifdef USE_PORTMIDI
		struct Input final : MidiInput {
			PortMidiStream* stream = nullptr;
			explicit Input(int id) {
				if (id < 0 || id >= Pm_CountDevices()) throw std::runtime_error("Invalid PortMidi device ID");
				auto info = Pm_GetDeviceInfo(id);
				if (!info) throw std::runtime_error("Invalid PortMidi device ID");
				std::string name = info->name ? info->name : "Unknown MIDI device";
				if (!info->input) throw std::runtime_error(name + ": The PortMidi device is an output device (input device needed)");
				if (info->opened) throw std::runtime_error(name + ": The PortMidi device is already open");
				if (Pm_OpenInput(&stream, id, nullptr, 1024, nullptr, nullptr))
					throw std::runtime_error(name + ": Pm_OpenInput failed");
			}
			~Input() override { if (stream) Pm_Close(stream); }
			std::uint32_t read() noexcept override {
				PmEvent event;
				return Pm_Read(stream, &event, 1) == 1 ? static_cast<std::uint32_t>(event.message) : 0u;
			}
		};
#endif

		struct Ports final : ControllerHost {
			rust::Vec<std::uint8_t> joystick_name(std::int32_t instance) const override {
				// Look up the current instance after hotplug without decoding profile bytes.
				auto joy = SDL_JoystickFromInstanceID(instance);
				auto name = joy ? SDL_JoystickName(joy) : nullptr;
				return bytes(name ? name : "Unknown joystick");
			}
#ifdef USE_PORTMIDI
			bool started = false;
			std::unordered_map<unsigned, std::unique_ptr<MidiInput>> pending;
			rust::String start_midi() override {
				Pm_Initialize();
				started = true;
				return nativeText(config["game/midi_input"].text());
			}
			~Ports() override {
				pending.clear();
				if (started) Pm_Terminate();
			}
			std::int32_t count() const noexcept override { return Pm_CountDevices(); }
			PortInfo info(std::int32_t id) const override {
				auto device = Pm_GetDeviceInfo(id);
				if (!device) return {};
				return {device->name != nullptr, bool(device->input), bool(device->opened), bytes(device->name)};
			}
			void open(std::int32_t id) override { pending.emplace(id, std::make_unique<Input>(id)); }
			rust::Vec<MidiStream> inputs() override {
				rust::Vec<MidiStream> streams;
				streams.reserve(pending.size());
				for (auto& [id, stream] : pending) streams.push_back({id, std::move(stream)});
				pending.clear();
				return streams;
			}
#else
			rust::String start_midi() override { return {}; }
			std::int32_t count() const noexcept override { return 0; }
			PortInfo info(std::int32_t) const override { return {}; }
			void open(std::int32_t) override {}
			rust::Vec<MidiStream> inputs() override { return {}; }
#endif
		};
	}

	rust::Box<ControllerState> openControllers() {
		return controllers(IcuXmlDecoder{}, std::make_unique<Ports>());
	}
}
