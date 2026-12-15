#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

namespace devices {
	struct Device;
	struct Request;
	struct Callback;

	// Each successful open transfers ownership to the session. The callback
	// stays in the stream until PortAudio has closed the device.
	struct NativeStream {
		virtual ~NativeStream() = default;
		virtual void start_stream(rust::Box<Callback>) = 0;
		virtual void stop_stream() = 0;
	};

	struct StreamHost {
		virtual ~StreamHost() = default;
		virtual rust::Vec<Device> available(std::int32_t backend) = 0;
		virtual std::unique_ptr<NativeStream> open_stream(Request const& request, std::int32_t index) = 0;
	};
}
