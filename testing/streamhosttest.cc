#include "common.hh"
#include "performous-core/src/playback.rs.h"
#include <optional>
#include <stdexcept>
#include <vector>

namespace {
	class DeviceSetup final: public devices::StreamHost {
		struct Stream final: devices::NativeStream {
			DeviceSetup& setup;
			int id;
			std::optional<rust::Box<devices::Callback>> callback;
			explicit Stream(DeviceSetup& host): setup(host), id(++host.opened) {}
			~Stream() override { setup.calls.emplace_back("close " + std::to_string(id)); }
			void start_stream(rust::Box<devices::Callback> state) override {
				callback.emplace(std::move(state));
				float samples[8]{};
				if ((*callback)->render({samples, 8})) setup.calls.emplace_back("output");
				setup.calls.emplace_back("start");
				if (setup.failStart > 0) { --setup.failStart; throw std::runtime_error("start failed"); }
			}
			void stop_stream() override {
				setup.calls.emplace_back("stop " + std::to_string(id));
				if (setup.failStop > 0) { --setup.failStop; throw std::runtime_error("stop failed"); }
			}
		};
	public:
		std::vector<std::string> calls;
		int opened = 0;
		int failOpen = 0;
		int failStart = 0;
		int failStop = 0;

		rust::Vec<devices::Device> available(std::int32_t backend) override {
			calls.emplace_back("enumerate " + std::to_string(backend));
			rust::Vec<devices::Device> devices;
			devices.push_back({1, 17, "USB", "USB", 3, 2});
			return devices;
		}
		std::unique_ptr<devices::NativeStream> open_stream(devices::Request const& request, std::int32_t index) override {
			calls.emplace_back("open " + std::to_string(index) + " " + std::to_string(request.rate));
			if (failOpen > 0) { --failOpen; throw std::runtime_error("open failed"); }
			return std::make_unique<Stream>(*this);
		}
		void run(std::initializer_list<std::string> lines) {
			settings::Control config{};
			for (auto const& line: lines)
				config.append({reinterpret_cast<std::uint8_t const*>(line.data()), line.size()});
			auto session = devices::start_streams(*this, "Auto", {config.text.data(), config.text.size()}, 2);
			EXPECT_EQ(session->is_open(), opened != 0);
			for (auto const& route: microphone::stream_inputs(*session).routes())
				calls.emplace_back(std::string(route.name) + " " + std::to_string(route.index));
		}
	};
}

TEST(DeviceSetup, openFailureLeavesChannelsForTheNextRule) {
	DeviceSetup host;
	host.failOpen = 1;
	host.run({"dev=USB out=2 mics=red", "mics=,red,blue out=2 rate=44100"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "open 17 48000",
		"enumerate 1337", "open 17 44100", "output", "start", "OUT 17", "red 17", "blue 17", "stop 1", "close 1"));
}

TEST(DeviceSetup, startFailureKeepsAssignmentsAndContinues) {
	DeviceSetup host;
	host.failStart = 1;
	host.failStop = 1;
	host.run({"dev=USB out=2 mics=red", "mics=red,blue,green out=2"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "open 17 48000", "output", "start",
		"enumerate 1337", "open 17 48000", "start", "OUT 17", "red 17", "blue 17",
		"stop 1", "stop 2", "close 1", "close 2"));
}

TEST(DeviceSetup, skipsInvalidMissingAndUnderpoweredDevices) {
	DeviceSetup host;
	host.run({"unknown=value", "dev=Missing out=2", "dev=USB in=1 out=4", "out=2"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "enumerate 1337", "enumerate 1337",
		"open 17 48000", "output", "start", "OUT 17", "stop 1", "close 1"));
}
