#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <cstdlib>

namespace library {
	struct Entry;
	struct Cached;
	struct Header;

	// Use the same stream as a freshly parsed song, including stale entries.
	inline std::int32_t song_random_index() noexcept { return std::rand(); }

	// The loading thread owns the visitor for one directory. The desktop
	// captures metadata while holding the browser lock for a repeated song.
	struct Visitor {
		virtual ~Visitor() = default;
		virtual void visit(Entry const&, rust::Slice<Cached>, rust::Vec<Header>&) = 0;
	};
}

namespace library {
	// Native encoding and localization calls are synchronous on the reader.
	struct ChartText {
		virtual ~ChartText() = default;
		virtual rust::String decode(rust::Slice<std::uint8_t const> bytes, rust::Slice<std::uint8_t const> filename) const = 0;
		virtual rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const = 0;
		virtual rust::String section_title(rust::Slice<std::uint8_t const> bytes) const = 0;
		virtual rust::String together() const = 0;
		virtual bool turkic() const = 0;
	};
}
