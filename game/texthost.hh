#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

class Window;
class Texture;
namespace textures { struct Layout; struct Quad; }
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
		virtual std::shared_ptr<Texture> image(rust::Str name) const = 0;
		virtual textures::Layout area(Texture const&) const noexcept = 0;
		virtual void image_at(Window&, Texture const&, textures::Layout const&) const = 0;
		virtual void paint_quad(Window&, Texture const&, textures::Quad const&) const = 0;
		virtual TextTheme style(rust::Str name) const = 0;
		virtual float text_lod() const = 0;
		virtual float screen_height() const noexcept = 0;
		virtual std::unique_ptr<TextImage> render(rust::Slice<std::uint8_t const>, TextTheme const&, float, TextSize&, textures::Layout&) const = 0;
		virtual TextSize measure(rust::Slice<std::uint8_t const>, TextTheme const&, float) const = 0;
	};
}
