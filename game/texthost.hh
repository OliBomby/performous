#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

class Window;
class Texture;
namespace dance { struct Sprite; }
namespace settings { struct Registry; }
namespace textures { struct Raster; struct Layout; struct Quad; struct Vertex; }
namespace display { struct LyricColors; struct Transforms; }

namespace notegraph {
	struct Strip;
	struct TextSize;
	struct TextTheme;

	struct TextImage {
		virtual ~TextImage() = default;
		virtual void paint(Window&, textures::Layout const&, rust::Slice<display::LyricColors const>) = 0;
	};

	struct Painter {
		virtual ~Painter() = default;
		virtual rust::Vec<std::uint8_t> theme_path(rust::Str name) const = 0;
		virtual std::shared_ptr<Texture> image(rust::Str name) const = 0;
		virtual textures::Layout area(Texture const&) const noexcept = 0;
		virtual std::shared_ptr<Texture> open_image(rust::Slice<std::uint8_t const>) const = 0;
		virtual void upload_image(std::shared_ptr<Texture> const&, textures::Raster const&, std::uint8_t) const = 0;
		virtual void ensure_levels(std::shared_ptr<Texture> const&, std::uint8_t) const = 0;
		virtual float screen_width() const noexcept = 0;
		virtual settings::Registry const& settings() const noexcept = 0;
		virtual float pixel_width(Texture const&) const noexcept = 0;
		virtual bool empty_image(Texture const&) const noexcept = 0;
		virtual void set_area(std::shared_ptr<Texture> const&, textures::Layout const&) const = 0;
		virtual void place_image(Window&, std::shared_ptr<Texture> const&, textures::Layout const&) const = 0;
		virtual void fill_background(Window&, textures::Quad const&) const = 0;
		virtual void solid_triangles(Window&, rust::Slice<textures::Vertex const>) const = 0;
		virtual void triangles(Window&, Texture const&, rust::Slice<textures::Vertex const>) const = 0;
		virtual void image_at(Window&, Texture const&, textures::Layout const&) const = 0;
		virtual void paint_quad(Window&, Texture const&, textures::Quad const&) const = 0;
		virtual void strips(Window&, Texture const&, rust::Slice<textures::Vertex const>, rust::Slice<Strip const>) const = 0;
		virtual void sprites(Window&, Texture const&, rust::Slice<dance::Sprite const>, rust::Slice<textures::Vertex const>) const = 0;
		virtual float random_phase() const noexcept = 0;
		virtual display::Transforms& layers(Window&) const noexcept = 0;
		virtual void sync_layers(Window&, bool colorOnly) const noexcept = 0;
		virtual rust::String translate(rust::Str) const = 0;
		virtual rust::String title_case(rust::Str) const = 0;
		virtual TextTheme style(rust::Str name) const = 0;
		virtual float text_lod() const = 0;
		virtual float screen_height() const noexcept = 0;
		virtual std::unique_ptr<TextImage> render(rust::Slice<std::uint8_t const>, TextTheme const&, float, TextSize&, textures::Layout&) const = 0;
		virtual TextSize measure(rust::Slice<std::uint8_t const>, TextTheme const&, float) const = 0;
	};
}
