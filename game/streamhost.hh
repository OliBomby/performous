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
	// PortAudio owns the descriptors. Copy just the fields requested
	// by the current lookup before returning to the Rust caller.
	struct Discovery {
		virtual ~Discovery() = default;
		virtual std::int32_t api_count() const noexcept = 0;
		virtual Lookup lookup(std::int32_t type) const noexcept = 0;
		virtual Api describe(std::int32_t index, bool with_name) const = 0;
		virtual Device device(std::int32_t api, std::int32_t local) const = 0;
	};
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
		virtual rust::String description() const { return {}; }
		virtual rust::Vec<Device> available(std::int32_t backend) = 0;
		virtual std::unique_ptr<NativeStream> open_stream(Request const& request, std::int32_t index) = 0;
	};
}

namespace settings { struct Control; }
namespace textures { struct Layout; }
namespace vocals { struct StarColor; }

namespace devices {
	struct Route;
	struct Row;
	struct Areas;
	enum class Notice: std::uint8_t;
	// Resolved on demand because restarting PortAudio invalidates the
	// previous session's route list, even if the device names match.
	struct Panel {
		virtual ~Panel() = default;
		virtual void notice(Notice) = 0;
		virtual void intro() = 0;
		virtual void pause() = 0;
		virtual bool defaults() const = 0;
		virtual settings::Control& preferences() = 0;
		virtual void reset(bool system) = 0;
		virtual void write() = 0;
		virtual void restart() = 0;
		virtual void music() = 0;
		virtual rust::Slice<Route const> routes() const = 0;
		virtual void background() = 0;
		virtual Areas areas() const = 0;
		virtual void size_icons(textures::Layout const&, textures::Layout const&) = 0;
		virtual void row(Row const&, float x, textures::Layout const&) = 0;
		virtual void icon(bool output, vocals::StarColor, textures::Layout const&) = 0;
		virtual void selector(textures::Layout const&) = 0;
		virtual void help() = 0;
	};
}
