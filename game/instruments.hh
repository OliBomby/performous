#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace input { enum class DevType: std::uint32_t; }

class Window;
namespace charts { struct VocalLine; }
namespace notegraph {
	enum class SingerPosition: std::uint8_t;
	struct Line;
}

namespace sing {
	struct SingerView {
		virtual ~SingerView() = default;
		virtual charts::VocalLine const& part() const = 0;
		virtual void staff(Window&, double time, notegraph::SingerPosition) = 0;
		virtual void lyric(Window&, notegraph::Line const&) = 0;
		virtual void drawScore(Window&, notegraph::SingerPosition) = 0;
	};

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
