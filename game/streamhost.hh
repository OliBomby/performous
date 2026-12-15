#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

namespace playback { struct Output; }
namespace microphone { struct Inputs; }

namespace devices {
	struct Device;
	struct Api;
	struct Lookup;
	struct NativeStream;
	struct StreamSpec;
	// PortAudio owns the descriptors. Copy just the fields requested
	// by the current lookup before returning to the Rust caller.
	struct Discovery {
		virtual ~Discovery() = default;
		virtual std::int32_t api_count() const noexcept = 0;
		virtual Lookup lookup(std::int32_t type) const noexcept = 0;
		virtual Api describe(std::int32_t index, bool with_name) const = 0;
		virtual Device device(std::int32_t api, std::int32_t local) const = 0;
		virtual std::unique_ptr<NativeStream> open_stream(StreamSpec const& request) const = 0;
	};
	struct Callback;

	// Each successful open transfers ownership to the session. The callback
	// stays in the stream until PortAudio has closed the device.
	struct NativeStream {
		virtual ~NativeStream() = default;
		virtual void start_stream(rust::Box<Callback>) = 0;
		virtual void stop_stream() = 0;
	};

}
