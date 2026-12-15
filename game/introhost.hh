#pragma once

#include <cstddef>
namespace display { struct Matrix; }
namespace menus {
	struct IntroItem;
	struct Row;
	// Borrows the current theme and configuration bindings for one frame.
	struct IntroPainter {
		virtual ~IntroPainter() = default;
		virtual void background(display::Matrix const&) = 0;
		virtual void artwork(std::size_t) = 0;
		virtual void comment(IntroItem const&) = 0;
		virtual void help() = 0;
		virtual void size_highlight(float width, float height) = 0;
		virtual bool adjustable(std::size_t binding) const = 0;
		virtual void begin_row(float alpha) = 0;
		virtual void highlight(float x, float y) = 0;
		virtual float option(IntroItem const&, Row const&, float x, float opacity) = 0;
		virtual void value(std::size_t binding, float x, float y) = 0;
		virtual void end_row() noexcept = 0;
	};
}
