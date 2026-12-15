#pragma once

#include "rust/cxx.h"
#include <array>
#include <cstddef>
#include <cstdint>

namespace display { struct Matrix; }
namespace settings { struct Item; }
namespace menus {
	struct OverlayPainter {
		using Text = rust::Slice<std::uint8_t const>;
		virtual ~OverlayPainter() = default;
		virtual float line_height() const = 0;
		virtual void backdrop(float width, float height) = 0;
		virtual float label(Text, bool selected, float x, float y) = 0;
		virtual void icon(std::array<float, 4> color, float x, float y, float height) = 0;
		virtual void hint(Text, float bottom) = 0;
	};

	struct Row;
	// Borrows the current theme and configuration bindings for one frame.
	struct IntroPainter {
		virtual ~IntroPainter() = default;
		virtual void background(display::Matrix const&) = 0;
		virtual void artwork(std::size_t) = 0;
		virtual void comment(rust::Str) = 0;
		virtual void help() = 0;
		virtual void size_highlight(float width, float height) = 0;
		virtual rust::Vec<std::uint8_t> formatted(settings::Item const&) const = 0;
		virtual void begin_row(float alpha) = 0;
		virtual void highlight(float x, float y) = 0;
		virtual float option(rust::Slice<std::uint8_t const>, Row const&, float x, float opacity) = 0;
		virtual void value(settings::Item const&, float x, float y) = 0;
		virtual void end_row() noexcept = 0;
	};
}

namespace settings { struct Control; }
namespace menus {
	struct Location;
	struct FolderHost {
		using Bytes = rust::Slice<std::uint8_t const>;
		virtual ~FolderHost() = default;
		virtual Location location(Bytes path) const = 0;
		virtual rust::String display_name(Bytes path) const = 0;
		virtual void warning(Bytes path, rust::Str message, bool display) const = 0;
		virtual settings::Control& folders() = 0;
		virtual bool hidden() const = 0;
		virtual void show_hidden(bool enabled) = 0;
		virtual void pause() = 0;
		virtual void intro() = 0;
		virtual void selected(rust::Str name) const = 0;
		virtual void background(float height) = 0;
		virtual void highlight(float x, float y) = 0;
		virtual void title(Row const&, rust::Str name, float x, float alpha) = 0;
		virtual void comment(rust::Str text) = 0;
	};
}

namespace menus {
	struct Preferences {
		virtual ~Preferences() = default;
		virtual settings::Item& item(rust::Str binding) = 0;
		virtual rust::String display(rust::Str binding) const = 0;
		virtual void language(rust::Str binding) = 0;
		virtual void reset_shaders() = 0;
		virtual void save(bool system) = 0;
		virtual void reset_paths(bool system) = 0;
		virtual void pause() = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void finish() = 0;
	};
}
