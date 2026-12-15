#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

namespace highscores { struct Board; }

namespace profiles {
	struct NameSearch {
		virtual ~NameSearch() = default;
		virtual bool matches(rust::Str name) = 0;
	};

	// Native theme lookup and locale formatting borrow values synchronously.
	struct Resources {
		virtual ~Resources() = default;
		virtual std::unique_ptr<NameSearch> search(rust::Str text) const = 0;
		virtual rust::Vec<std::uint8_t> image(rust::Str name, std::uint32_t id, rust::Str picture) const = 0;
		virtual std::uint32_t minimum_score() const = 0;
		virtual rust::String points(std::uint32_t score) const = 0;
		virtual rust::String number(std::uint32_t score) const = 0;
		virtual rust::String date(std::int64_t timestamp, rust::Str format) const = 0;
	};
}

namespace textures { struct Layout; struct Uv; }
namespace profiles {
	struct ScoreEntry;
	struct Profiles;
	struct EntryHost {
		virtual ~EntryHost() = default;
		virtual Profiles& players() = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void pause() = 0;
		virtual bool submit(ScoreEntry&) = 0;
		virtual void background() = 0;
		virtual textures::Layout portrait(rust::Slice<std::uint8_t const> path) = 0;
		virtual void draw_pair(textures::Layout const&, textures::Layout const&, textures::Uv, float alpha) = 0;
		using Text = rust::Slice<std::uint8_t const>;
		virtual void labels(Text song, Text order) = 0;
		virtual void score() = 0;
	};
}
