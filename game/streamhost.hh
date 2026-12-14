#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace devices {
	struct Device;
	struct Request;
	struct Routing;

	// Each successful open appends a stream. Connect and start always
	// operate on that stream, with the device kept alive until shutdown.
	struct StreamHost {
		virtual ~StreamHost() = default;
		virtual rust::Vec<Device> available(std::int32_t backend) = 0;
		virtual void open_stream(Request const& request, std::int32_t index) = 0;
		virtual void connect(Routing const& routing) = 0;
		virtual void start_stream() = 0;
	};
}
