#pragma once

#include "rust/cxx.h"
#include <algorithm>
#include <cstdint>

namespace input { enum class DevType: std::uint32_t; }

class Window;
class Texture;
namespace playback { struct Output; }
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

namespace textures { struct Layout; struct Vertex; }

namespace instrument {
	struct Change;
	struct MenuActions {
		virtual ~MenuActions() = default;
		virtual void saveReport() = 0;
		virtual void activate(rust::Str) = 0;
		virtual Change adjustment() = 0;
		virtual void finalizeTrackChange() = 0;
		virtual bool selectLevel(int level) = 0;
		virtual void rejoin() = 0;
		virtual void updateJoinMenu() = 0;
	};

	struct TailRow;
	struct Primitives {
		using Vertices = rust::Slice<textures::Vertex const>;
		virtual ~Primitives() = default;
		virtual void bind(Window&, Texture const&) = 0;
		virtual void solid(Window&) = 0;
		virtual void release() noexcept = 0;
		virtual void depth(bool) = 0;
		virtual void strip(Vertices, bool) const = 0;
		virtual void triangles(Vertices) const = 0;
		virtual void object(Window&, Vertices) const = 0;
		virtual void shake(rust::Slice<TailRow>) const noexcept = 0;
	};

	struct BandSignals {
		virtual ~BandSignals() = default;
		virtual bool paused() const noexcept = 0;
		virtual double noise() const noexcept = 0;
		virtual std::uint32_t random_index() const noexcept = 0;
		virtual void sample(rust::Str name) const = 0;
		virtual rust::String message(rust::Str key) const = 0;
		virtual void drum_hit(double time, std::uint32_t layer, std::uint32_t fret) const = 0;
	};
}

namespace dance {
	// Equal end times must retain the permutation produced by the platform.
	template<class Step> void sort_steps(rust::Slice<Step> steps) {
		std::sort(steps.begin(), steps.end(), [](auto const& a, auto const& b) { return a.end < b.end; });
	}
}
