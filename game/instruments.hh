#pragma once

#include "rust/cxx.h"
#include <algorithm>
#include <cstdint>

class Game;
class Window;
class Texture;
namespace library { struct Chart; }
namespace sing { struct Stage; }
namespace playback { struct Output; }
void drawInstruments(Game&, sing::Stage&, playback::Output const&, library::Chart const&, double);

namespace textures { struct Layout; struct Vertex; }

namespace instrument {
	struct Commands {
		virtual ~Commands() = default;
		virtual void activate(rust::Str) const = 0;
		virtual void flash(rust::Slice<std::uint8_t const>) const = 0;
	};

	struct Primitives {
		using Vertices = rust::Slice<textures::Vertex const>;
		virtual ~Primitives() = default;
		virtual void check_draw(bool) = 0;
		virtual void bind(Window&, Texture const&) = 0;
		virtual void solid(Window&) = 0;
		virtual void release() noexcept = 0;
		virtual void depth(bool) = 0;
		virtual void strip(Vertices, bool) const = 0;
		virtual void triangles(Vertices) const = 0;
		virtual void object(Window&, Vertices) const = 0;
	};

}

namespace dance {
	// Equal end times must retain the permutation produced by the platform.
	template<class Step> void sort_steps(rust::Slice<Step> steps) {
		std::sort(steps.begin(), steps.end(), [](auto const& a, auto const& b) { return a.end < b.end; });
	}
}
