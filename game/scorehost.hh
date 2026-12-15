#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace profiles {
	// Native theme lookup and locale formatting borrow values synchronously.
	struct Resources {
		virtual ~Resources() = default;
		virtual rust::Vec<std::uint8_t> image(rust::Str name, std::uint32_t id, rust::Str picture) const = 0;
		virtual std::uint32_t minimum_score() const = 0;
		virtual rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const = 0;
		virtual rust::String number(std::uint32_t score) const = 0;
		virtual rust::String date(std::int64_t timestamp, rust::Str format) const = 0;
	};
}
