#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

struct _FcConfig;
class Window;
class Texture;
namespace xml { struct Decoder; }
namespace dance { struct Sprite; }
namespace settings { struct Registry; }
namespace textures { struct Raster; struct Layout; struct Quad; struct Vertex; }
namespace display { struct LyricColors; struct Transforms; }

namespace notegraph {
	using FontConfig = _FcConfig;
	bool add_font(FontConfig&, rust::Slice<std::uint8_t const>);
	bool build_fonts(FontConfig&) noexcept;
	void use_fonts(FontConfig&) noexcept;
	rust::String font_map();
	bool uses_freetype() noexcept;
	rust::String switch_to_freetype();

	struct Strip;
	struct TextSize;
	struct TextTheme;
	struct Font;
	struct TabStops;

	struct TextLayout {
		virtual ~TextLayout() = default;
		virtual void configure(Font const&, rust::Str) = 0;
		virtual TextSize extents(rust::Slice<std::uint8_t const>) = 0;
		virtual void tabs(TabStops const&) = 0;
	};

	struct TextImage {
		virtual ~TextImage() = default;
		virtual void paint(Window&, textures::Layout const&, rust::Slice<display::LyricColors const>) = 0;
	};

	struct Painter {
		virtual ~Painter() = default;
		virtual xml::Decoder const& decoder() const noexcept = 0;
		virtual std::shared_ptr<Texture> blank_texture() const = 0;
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
		virtual float screen_height() const noexcept = 0;
		virtual std::unique_ptr<TextImage> render(rust::Slice<std::uint8_t const>, TextTheme const&, float, TextSize&, textures::Layout&) const = 0;
	};
}
