#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

class Window;
namespace textures { struct Layout; }
namespace display { struct LyricColors; }

namespace notegraph {
	struct TextSize;
	struct TextTheme;

	struct TextImage {
		virtual ~TextImage() = default;
		virtual void paint(Window&, textures::Layout const&, rust::Slice<display::LyricColors const>) = 0;
	};

	struct Painter {
		virtual ~Painter() = default;
		virtual TextTheme option_style(bool instrument, float& factor) const = 0;
		virtual std::unique_ptr<TextImage> render(rust::Slice<std::uint8_t const>, TextTheme const&, float, TextSize&, textures::Layout&) const = 0;
		virtual TextSize measure(rust::Slice<std::uint8_t const>, TextTheme const&, float) const = 0;
	};
}
