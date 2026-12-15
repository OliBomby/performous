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

namespace encoding { struct Codecs; }
namespace settings { struct Registry; }

namespace catalog {
	struct Text {
		virtual ~Text() = default;
		virtual encoding::Codecs const& codecs() const noexcept = 0;
		virtual settings::Registry const& settings() const noexcept = 0;
	};
}

namespace library {
	struct ChartText: catalog::Text {
		catalog::Text const& locale() const noexcept { return *this; }
		virtual std::int64_t folder_time(rust::Slice<std::uint8_t const> folder) const = 0;
		virtual rust::String together() const = 0;
		virtual rust::String language() const = 0;
		virtual rust::String decimal(double value, bool single) const = 0;
	};
}
