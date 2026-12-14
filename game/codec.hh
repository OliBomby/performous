#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace playback {
	enum class Packet: std::uint8_t;
	enum class Status: std::uint8_t;
	struct Timeline;
	struct Video;
	struct Stream;

	// Exclusive ownership transfers to one Rust worker. Implementations must
	// own all resources, support destruction on that worker and never retain
	// references passed to their methods.
	struct Codec {
		virtual ~Codec() = default;
		virtual void open_video() = 0;
		virtual bool seek(std::int64_t timestamp) = 0;
		virtual Packet read_packet() = 0;
		virtual Status send_packet(bool retry) = 0;
		virtual Status receive_audio(Timeline& time, Stream const& out) = 0;
		virtual Status receive_video(Timeline& time, Video const& out) = 0;
		virtual void report(rust::Str message) const = 0;
	};
}
