#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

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
		virtual void store_order(std::uint16_t order) = 0;
		virtual void reload() = 0;
		virtual bool changed() const = 0;
		virtual rust::Vec<library::Live> snapshot(bool consume) = 0;
		virtual void prepare_filter(rust::Str query) = 0;
		virtual library::Chart const& metadata(Song const&) const noexcept = 0;
		virtual bool matches(Song const&) = 0;
		virtual void set_strength() const = 0;
		virtual std::int64_t number(library::Live const&, Order) const = 0;
		virtual void log_times(rust::Slice<library::Live const>, rust::Slice<Key const>) const = 0;
#ifdef _WIN32
		virtual std::int32_t compare_paths(library::Live const&, library::Live const&) const noexcept = 0;
#endif
	};
}

namespace playback { struct Output; }
namespace textures { struct Vertex; }
namespace display { struct Matrix; }
namespace browser {
	struct Frame;
	struct Background;
	struct ImageSize;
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

	struct Painter {
		using Text = rust::Slice<std::uint8_t const>;
		virtual ~Painter() = default;
		virtual Frame frame() const noexcept = 0;
		virtual library::Chart const& chart() const = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual double video_delay() const = 0;
		virtual void prepare_video(double time) = 0;
		virtual void begin_media() = 0;
		virtual void default_layer() = 0;
		virtual ImageSize image_size() const = 0;
		virtual void image(Background const&) = 0;
		virtual void video(double time) = 0;
		virtual void end_media() noexcept = 0;
		virtual void ground() = 0;
		virtual void cover(std::size_t index, display::Matrix const&, float brightness) = 0;
		virtual std::size_t begin_queue(float brightness) = 0;
		virtual void queued(std::size_t index, display::Matrix const&) = 0;
		virtual void end_queue() noexcept = 0;
		virtual bool queue_empty() const = 0;
		virtual rust::String scores() const = 0;
		virtual void jukebox_art() = 0;
		virtual void title(Text) = 0;
		virtual void order_label(Text) = 0;
		virtual void instruments(rust::Slice<textures::Vertex const>) = 0;
		virtual void high_scores(Text) = 0;
		virtual void popup(rust::Slice<rust::String const>, std::size_t) = 0;
	};
}
