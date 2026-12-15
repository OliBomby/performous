#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace input { enum class DevType: std::uint32_t; }

namespace sing {
	// Owned by the band's Rust vector. All callbacks stay on the drawing thread.
	struct InstrumentView {
		virtual ~InstrumentView() = default;
		virtual bool dead() const = 0;
		virtual bool joining(double time) const = 0;
		virtual bool menuOpen() const = 0;
		virtual void closeMenu() = 0;
		virtual void drawMenu() = 0;
		virtual void engine() = 0;
		virtual void position(float center, float width) = 0;
		virtual void draw(double time) = 0;
		virtual double correctness() const = 0;
		virtual double getWhammy() const = 0;
		virtual rust::String trackLabel() const = 0;
		virtual rust::String modeTitle() const = 0;
		virtual unsigned getScore() const = 0;
		virtual input::DevType getGraphType() const = 0;
	};
}
