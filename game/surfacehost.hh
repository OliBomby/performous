#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace images { struct Screenshot; }
namespace settings { struct Item; struct Registry; }
namespace desktop { enum class Layer: std::uint8_t; }
namespace display {
	struct Rect;
	struct Extent;
	struct VertexLayout;
	struct Uniforms;
	struct Viewports;
	struct Eye;
	struct Transforms;

	// One draw on the GL thread. The adapter holds the active texture
	// binding until both eyes have been drawn or drawing unwinds.
	struct RenderTarget {
		virtual ~RenderTarget() = default;
		virtual float screen_height() const noexcept = 0;
		virtual Transforms& layers() noexcept = 0;
		virtual void sync_layers(bool colorOnly) noexcept = 0;
		virtual void release_texture() noexcept = 0;
		virtual void notice(rust::Str message) = 0;
		virtual void setup(bool stereo) = 0;
		virtual void direct(bool split) = 0;
		virtual void draw_screen() = 0;
		virtual void draw_banners(desktop::Layer layer) = 0;
		virtual Extent bind_buffer() = 0;
		virtual void render_buffer(Extent eye) = 0;
		virtual void unbind_buffer() noexcept = 0;
		virtual Extent composite() = 0;
		virtual void draw_eye(Eye const&) = 0;
	};

	// An SDL window and GL context on the calling thread.
	struct Surface {
		virtual ~Surface() = default;
		virtual bool logical_pixels() const noexcept = 0;
		virtual bool set_attribute(std::uint32_t id, std::int32_t value) const noexcept = 0;
		virtual bool get_attribute(std::uint32_t id, std::int32_t& value) const noexcept = 0;
		virtual settings::Registry const& settings() const noexcept = 0;
		virtual settings::Item& setting(rust::Str key) = 0;
		virtual bool viewport_array() const noexcept = 0;
		virtual std::int32_t gl_version() const noexcept = 0;
		virtual void init_buffers(VertexLayout const&) const = 0;
		virtual Uniforms const& uniform_blocks() const noexcept = 0;
		virtual Extent canvas() const noexcept = 0;
		virtual void initialize_view(Viewports const&, std::uint32_t program) const = 0;
		virtual rust::Vec<std::uint8_t> gl_info(std::uint32_t field) const = 0;
		virtual void read_rgb(images::Screenshot& frame) const noexcept = 0;
		virtual void set_canvas(Extent extent) const = 0;
	};
}
