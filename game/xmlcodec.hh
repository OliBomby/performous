#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace xml {
	struct Decoder {
		virtual ~Decoder() = default;
		virtual rust::Vec<std::uint8_t> display_path(rust::Slice<std::uint8_t const> filename) const = 0;
		virtual rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const = 0;
	};
}
