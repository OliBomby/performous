#pragma once

#include "rust/cxx.h"
#include "song_fwd.hh"
#include <algorithm>
#include <memory>
#include <random>

namespace menus { struct Caption; struct Row; }
namespace display { struct Matrix; }
namespace playlist {
	// Keep the platform's shuffle algorithm and random engine. Rust lends
	// the queue exclusively while the permutation is applied.
	template<class Entry> void shuffle_entries(rust::Slice<Entry> entries) {
		std::shuffle(entries.data(), entries.data() + entries.size(), std::mt19937(std::random_device()()));
	}

	struct TrackInfo;
	// Each adapter holds its own view of the queue. An edit during
	// drawing never invalidates the track labels or cover being drawn.
	struct ScreenHost {
		virtual ~ScreenHost() = default;
		virtual void progress(rust::Str, float) = 0;
		virtual bool camera() = 0;
		virtual bool autoplay() const = 0;
		virtual bool empty() const = 0;
		virtual void graphics() = 0;
		virtual void release_theme() noexcept = 0;
		virtual void release_sources() noexcept = 0;
		virtual std::size_t snapshot() = 0;
		virtual TrackInfo track(std::size_t) = 0;
		virtual std::uint32_t timeout() const = 0;
		virtual rust::String translate(rust::Str) const = 0;
		virtual void toggle_pause() = 0;
		virtual void shuffle() = 0;
		virtual bool has_stage() const = 0;
		virtual std::shared_ptr<Song> take_next() = 0;
		virtual std::size_t reset_filter() = 0;
		virtual std::uint32_t random_index() const noexcept = 0;
		virtual std::shared_ptr<Song> pick(std::size_t) const = 0;
		virtual void set_song(std::shared_ptr<Song>) = 0;
		virtual void activate(rust::Str) = 0;
		virtual void background() = 0;
		virtual void webcam() = 0;
		virtual void title(rust::Slice<std::uint8_t const>, float x, menus::Row const&) = 0;
		virtual void popup(rust::Slice<menus::Caption const>, std::uint32_t selected) = 0;
		virtual bool edited() noexcept = 0;
		virtual void cover(std::size_t index, display::Matrix const&) = 0;
	};
}
