#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace xml {
	struct Decoder {
		virtual ~Decoder() = default;
		virtual rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const = 0;
	};
}
