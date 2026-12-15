#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>
#include <stdexcept>

namespace playback {
	enum class Packet: std::uint8_t;
	enum class Status: std::uint8_t;
	enum class TimestampMode: std::uint8_t;
	struct EncodedPacket;
	struct VideoFrame;
	struct AudioFrame;
	struct AudioBlock;
	struct AudioInfo;

	// Constructed, used and destroyed on one thread. No implementation
	// retains references to the queues or to the filename slice.
	struct Codec {
		virtual ~Codec() = default;
		virtual AudioInfo open_audio(std::uint32_t rate) = 0;
		virtual TimestampMode open_video() = 0;
		virtual void seek(std::int64_t timestamp) = 0;
		virtual EncodedPacket read_packet() = 0;
		virtual Status send_packet(bool retry, bool drain) = 0;
		virtual AudioFrame receive_audio() = 0;
		// The output slice borrows the codec until its next mutable call.
		virtual AudioBlock convert_audio(bool retry) = 0;
		virtual void audio_log(bool warning, rust::Str message) const = 0;
		virtual VideoFrame receive_video() = 0;
		virtual void convert_video(rust::Slice<std::uint8_t> pixels, std::uint32_t stride) = 0;
		virtual void report(rust::Str message) const = 0;
	};
#ifdef PERFORMOUS_CORE_ONLY
	// Standalone Cargo tests link the queue and timeline without FFmpeg.
	// MinGW also resolves unused CXX entry points in this translation unit.
	inline std::unique_ptr<Codec> make_codec(rust::Slice<std::uint8_t const>) {
		throw std::runtime_error("Opening media requires the Performous desktop build");
	}
#else
	std::unique_ptr<Codec> make_codec(rust::Slice<std::uint8_t const> filename);
#endif
}
