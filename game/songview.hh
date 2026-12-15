#pragma once

#include "rust/cxx.h"
#include <cstdint>

class Song;

namespace library {
	struct Chart;
	struct Live;
}

namespace browser {
	enum class Order: std::uint16_t;
	struct Key;

	// One browser operation on the calling thread, under the browser lock.
	// References into a song are valid for the lifetime of that live row.
	struct SongAccess {
		virtual ~SongAccess() = default;
		virtual library::Chart const& metadata(Song const&) const noexcept = 0;
		virtual bool matches(Song const&) = 0;
		virtual void set_strength() const = 0;
		virtual std::int64_t number(library::Live const&, Order) const = 0;
		virtual void log_times(rust::Slice<library::Live const>, rust::Slice<Key const>) const = 0;
#ifdef _WIN32
		virtual std::int32_t compare_paths(library::Live const&, library::Live const&) const noexcept = 0;
#else
		virtual rust::Slice<std::uint8_t const> folder(Song const&) const noexcept = 0;
#endif
	};
}
