#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

namespace playlist { struct NowPlaying; }
namespace catalog { struct Text; }
namespace highscores { struct Board; struct Store; }
namespace settings { struct Registry; }

namespace profiles {
	struct NameSearch {
		virtual ~NameSearch() = default;
		virtual bool matches(rust::Str name) = 0;
	};

	// The live settings registry outlives each profile and score lookup.
	struct Resources {
		virtual ~Resources() = default;
		virtual std::unique_ptr<NameSearch> search(rust::Str text) const = 0;
		virtual settings::Registry const& settings() const noexcept = 0;
		virtual rust::String points(std::uint32_t score) const = 0;
		virtual rust::String number(std::uint32_t score) const = 0;
		virtual rust::String date(std::int64_t timestamp, rust::Str format) const = 0;
	};
}

namespace vocals { struct Singers; }
namespace profiles {
	struct SongScores;
	struct Profiles;
	struct EntryFrame;
	struct EntryHost {
		virtual ~EntryHost() = default;
		virtual EntryFrame entry_frame() = 0;
		virtual SongScores song_scores() noexcept = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void pause() = 0;
	};
}
