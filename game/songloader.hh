#pragma once

#include "rust/cxx.h"
#include "song_fwd.hh"
#include <memory>
#include <cstdint>
#include <cstdlib>

namespace catalog { struct SongIndex; }

namespace library {
	struct ChartText;
	struct ExportSong;
	struct Chart;

	// Use the same stream as a freshly parsed song, including stale entries.
	inline std::int32_t song_random_index() noexcept { return std::rand(); }

	// The loading thread owns the visitor for the full scan. The desktop
	// captures metadata while holding the browser lock for a repeated song.
	struct Visitor {
		virtual ~Visitor() = default;
#ifdef _WIN32
		virtual rust::Vec<std::uint8_t> native_folder(rust::Slice<std::uint8_t const>) const = 0;
#endif
		virtual rust::Vec<std::uint8_t> display_path(rust::Slice<std::uint8_t const>) const = 0;
		virtual bool unchanged(rust::Slice<std::uint8_t const> path, std::int64_t mtime) const = 0;
		virtual ChartText const& chart_text() const noexcept = 0;
		virtual void link_song(catalog::SongIndex const&, std::shared_ptr<Chart> const&) const = 0;
		virtual void copy_collator() = 0;
		virtual rust::Vec<std::size_t> export_order(rust::Slice<ExportSong const>) const = 0;
	};
#ifdef PERFORMOUS_CORE_ONLY
	inline std::unique_ptr<Visitor> make_visitor() { return {}; }
#else
	std::unique_ptr<Visitor> make_visitor();
#endif
}

namespace library {
	// Native encoding and localization calls are synchronous on the reader.
	struct ChartText {
		virtual ~ChartText() = default;
		virtual std::int64_t folder_time(rust::Slice<std::uint8_t const> folder) const = 0;
		virtual void collate_chart(Chart&) const = 0;
		virtual rust::String decode(rust::Slice<std::uint8_t const> bytes, rust::Slice<std::uint8_t const> filename) const = 0;
		virtual rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const = 0;
		virtual rust::String section_title(rust::Slice<std::uint8_t const> bytes) const = 0;
		virtual rust::String together() const = 0;
		virtual bool turkic() const = 0;
		virtual rust::Vec<std::uint8_t> chart_label(rust::Slice<std::uint8_t const> filename) const = 0;
		virtual rust::Vec<std::uint8_t> asset_label(rust::Slice<std::uint8_t const> path, bool basename) const = 0;
		virtual rust::String decimal(double value, bool single) const = 0;
	};
}

namespace catalog {
	struct Keys;
	// These calls borrow the current locale only during a catalog operation.
	struct Text {
		virtual ~Text() = default;
		virtual Keys collate(rust::Str artist, rust::Str title) const = 0;
		virtual bool equal(rust::Slice<std::uint8_t const> key, rust::Str value) const = 0;
	};
}
