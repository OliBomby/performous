#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace browser { struct WebOrder; }

namespace remote {
	struct Song;
	struct Translation;
	enum class Added: std::uint8_t;

	// The dispatcher talks to the live desktop on one thread. All values
	// returned to the network layer own their strings and metadata.
	struct Host {
		virtual ~Host() = default;
		virtual void notify(rust::Str message) const = 0;
		virtual rust::Vec<std::uint8_t> asset(rust::Str path) const = 0;
		virtual rust::Vec<Translation> language() const = 0;
		virtual rust::Vec<Song> browse(rust::Str query, bool refresh, browser::WebOrder const& order) const = 0;
		virtual rust::Vec<Song> playlist() const = 0;
		virtual std::size_t queue_size() const = 0;
		virtual Added add(Song const& song) const = 0;
		virtual bool remove_song(std::uint32_t index) const = 0;
		virtual void move_song(std::uint32_t index, std::uint32_t position) const = 0;
		virtual void edited() const = 0;
	};
}
