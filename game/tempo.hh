#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

namespace playback {
	struct Beat;

	// Each detector lives entirely on the preview analysis thread.
	struct Tempo {
		virtual ~Tempo() = default;
		virtual Beat detect(rust::Slice<float> samples) = 0;
	};
#ifdef PERFORMOUS_CORE_ONLY
	inline std::unique_ptr<Tempo> make_tempo(std::uint32_t, std::uint32_t) { return {}; }
#else
	std::unique_ptr<Tempo> make_tempo(std::uint32_t rate, std::uint32_t hop);
#endif
}
