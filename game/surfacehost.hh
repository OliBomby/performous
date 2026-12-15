#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace display {
	struct Rect;
	struct Extent;
	struct Eye;

	// One draw on the GL thread. The adapter holds the active texture
	// binding until both eyes have been drawn or drawing unwinds.
	struct RenderTarget {
		virtual ~RenderTarget() = default;
		virtual void notice(rust::Str message) = 0;
		virtual void setup(bool stereo) = 0;
		virtual void direct(bool split) = 0;
		virtual void render_buffer() = 0;
		virtual Extent composite() = 0;
		virtual void draw_eye(Eye const&) = 0;
	};

	// An SDL window and GL context on the calling thread.
	struct Surface {
		virtual ~Surface() = default;
		virtual void dpi_hint(bool override_dpi) const noexcept = 0;
		virtual bool set_attribute(std::uint32_t id, std::int32_t value) const noexcept = 0;
		virtual bool get_attribute(std::uint32_t id, std::int32_t& value) const noexcept = 0;
		virtual std::int32_t display_count() const noexcept = 0;
		virtual bool display_bounds(std::int32_t index, Rect& bounds) const noexcept = 0;
		virtual Rect window_settings() const = 0;
		virtual rust::String last_error() const = 0;
		virtual bool create_window(Rect const& window, std::uint32_t flags) const noexcept = 0;
		virtual bool create_gl() const = 0;
		virtual std::int32_t gl_version() const noexcept = 0;
		virtual void init_buffers() const = 0;
		virtual void set_minimum(std::int32_t width, std::int32_t height) const noexcept = 0;
		virtual void get_position(std::int32_t& x, std::int32_t& y) const noexcept = 0;
		virtual rust::Vec<std::uint8_t> gl_info(std::uint32_t field) const = 0;
		virtual std::int32_t switch_mode(bool fullscreen) const noexcept = 0;
		virtual void restore(Rect const& window) const noexcept = 0;
		virtual void get_size(std::int32_t& width, std::int32_t& height) const noexcept = 0;
		virtual void show_cursor(bool visible) const noexcept = 0;
		virtual void allow_screensaver(bool enabled) const noexcept = 0;
		virtual void save_size(std::int32_t width, std::int32_t height) const = 0;
		virtual void native_size(std::int32_t& width, std::int32_t& height) const noexcept = 0;
		virtual void set_canvas(Extent extent) const = 0;
	};
}
