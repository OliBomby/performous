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
