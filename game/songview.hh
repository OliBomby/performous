#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

#include "song_fwd.hh"

namespace library {
	struct Chart;
	struct Live;
	struct Store;
}

namespace highscores { struct Book; }
namespace browser {
	struct Key;

	// One browser operation on the calling thread, under the browser lock.
	// References into a song are valid for the lifetime of that live row.
	struct SongAccess {
		virtual ~SongAccess() = default;
		virtual void store_order(std::uint16_t order) = 0;
		virtual void reload() = 0;
		virtual library::Store const& library_store() const noexcept = 0;
		virtual void prepare_filter(rust::Str query) = 0;
		virtual bool matches(Song const&) = 0;
		virtual void set_strength() const = 0;
		virtual highscores::Book const& score_book() const noexcept = 0;
		virtual std::uint16_t difficulty() const = 0;
		virtual std::int64_t file_time(Song const&) const = 0;
#ifdef _WIN32
		virtual rust::Vec<std::uint8_t> native_label(rust::Slice<std::uint8_t const>) const = 0;
#endif
#if defined(_WIN32) && !defined(__MINGW32__)
		virtual void sort_paths(rust::Slice<library::Live const>, rust::Slice<Key>) const = 0;
#endif
	};
}

namespace playback { struct Output; }
class Texture;
class Window;
namespace playlist { struct Queue; }
namespace browser {
	struct Frame;
	// A browser interaction never retains an input, title or path. The
	// current preview stays pinned until its replacement has loaded notes.
	struct Controls {
		virtual ~Controls() = default;
		virtual std::size_t queue_size() const = 0;
		virtual void append(std::shared_ptr<Song>) = 0;
		virtual void load_error() = 0;
		virtual void start_queue() = 0;
		virtual void shuffle() = 0;
		virtual void clear_queue() = 0;
		virtual void selected_option(rust::Str) = 0;
		virtual void activate(rust::Str) = 0;
		virtual void save_order() = 0;
		virtual void logo(bool) = 0;
		virtual bool has_preview() const noexcept = 0;
		virtual library::Chart& preview_chart() = 0;
		virtual void load_notes(std::shared_ptr<Song> const&) = 0;
		virtual void replace_media(std::shared_ptr<Song>) = 0;
		virtual bool suppress_center() const = 0;
		virtual bool videos_enabled() const = 0;
		virtual void background(rust::Slice<std::uint8_t const>) = 0;
		virtual void start_video() = 0;
	};

	struct Host {
		virtual ~Host() = default;
		virtual Frame frame() const noexcept = 0;
		virtual library::Chart const& chart() const = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual double video_delay() const = 0;
		virtual void prepare_video(double time) = 0;
		virtual float separation() const = 0;
		virtual Texture const& backdrop_image() const = 0;
		virtual void video(Window&, double time) = 0;
		virtual library::Chart const& at(std::size_t index) const = 0;
		virtual playlist::Queue const& queue() const noexcept = 0;
		virtual rust::String scores() const = 0;
	};
}
