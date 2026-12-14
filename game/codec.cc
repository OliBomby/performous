#include "ffmpeg.hh"

std::unique_ptr<playback::Codec> playback::make_codec(rust::Slice<std::uint8_t const> filename) {
	return std::make_unique<FFmpeg>(filename);
}
