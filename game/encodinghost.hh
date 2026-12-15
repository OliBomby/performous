#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <string>

namespace encoding {
	enum class Mapping: std::uint8_t;
	using Bytes = rust::Slice<std::uint8_t const>;

	struct Codecs {
		virtual ~Codecs() = default;
		virtual rust::String guess(Bytes, bool& reliable) const = 0;
		virtual void mapped(Bytes, rust::Str, Mapping, std::string&) const = 0;
		virtual bool equal(Bytes, rust::Str, Bytes, rust::Str) const = 0;
		virtual bool rtl(Bytes, rust::Str) const = 0;
	};
}
