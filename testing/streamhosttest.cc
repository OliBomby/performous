#include "common.hh"
#include "performous-core/src/devices.rs.h"
#include <stdexcept>
#include <vector>

namespace {
	class DeviceSetup final: public devices::StreamHost {
	public:
		std::vector<std::string> calls;
		int failOpen = 0;
		int failStart = 0;

		rust::Vec<devices::Device> available(std::int32_t backend) override {
			calls.emplace_back("enumerate " + std::to_string(backend));
			rust::Vec<devices::Device> devices;
			devices.push_back({1, 17, "USB", "USB", 3, 2});
			return devices;
		}
		void open_stream(devices::Request const& request, std::int32_t index) override {
			calls.emplace_back("open " + std::to_string(index) + " " + std::to_string(request.rate));
			if (failOpen > 0) { --failOpen; throw std::runtime_error("open failed"); }
		}
		void connect(devices::Routing const& routing) override {
			if (routing.playback) calls.emplace_back("output");
			for (auto const& mic: routing.mics)
				calls.emplace_back(std::string(mic.name) + " " + std::to_string(mic.channel));
		}
		void start_stream() override {
			calls.emplace_back("start");
			if (failStart > 0) { --failStart; throw std::runtime_error("start failed"); }
		}
		void run(std::initializer_list<std::string> lines) {
			settings::Control config{};
			for (auto const& line: lines)
				config.append({reinterpret_cast<std::uint8_t const*>(line.data()), line.size()});
			devices::start_streams(*this, "Auto", {config.text.data(), config.text.size()}, 2);
		}
	};
}

TEST(DeviceSetup, openFailureLeavesChannelsForTheNextRule) {
	DeviceSetup host;
	host.failOpen = 1;
	host.run({"dev=USB out=2 mics=red", "mics=,red,blue out=2 rate=44100"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "open 17 48000",
		"enumerate 1337", "open 17 44100", "output", "red 1", "blue 2", "start"));
}

TEST(DeviceSetup, startFailureKeepsAssignmentsAndContinues) {
	DeviceSetup host;
	host.failStart = 1;
	host.run({"dev=USB out=2 mics=red", "mics=red,blue,green out=2"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "open 17 48000", "output", "red 0", "start",
		"enumerate 1337", "open 17 48000", "blue 1", "start"));
}

TEST(DeviceSetup, skipsInvalidMissingAndUnderpoweredDevices) {
	DeviceSetup host;
	host.run({"unknown=value", "dev=Missing out=2", "dev=USB in=1 out=4", "out=2"});
	EXPECT_THAT(host.calls, ElementsAre("enumerate 1337", "enumerate 1337", "enumerate 1337",
		"open 17 48000", "output", "start"));
}
