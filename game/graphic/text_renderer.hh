#pragma once

#include "performous-core/src/graph.rs.h"

struct TextRenderer final: notegraph::Painter {
	rust::Vec<std::uint8_t> theme_path(rust::Str name) const override;
	std::shared_ptr<Texture> image(rust::Str name) const override;
	textures::Layout area(Texture const&) const noexcept override;
	std::shared_ptr<Texture> open_image(rust::Slice<std::uint8_t const>) const override;
	void upload_image(std::shared_ptr<Texture> const&, textures::Raster const&, std::uint8_t) const override;
	void ensure_levels(std::shared_ptr<Texture> const&, std::uint8_t) const override;
	float screen_width() const noexcept override;
	settings::Registry const& settings() const noexcept override;
	float pixel_width(Texture const&) const noexcept override;
	bool empty_image(Texture const&) const noexcept override;
	void set_area(std::shared_ptr<Texture> const&, textures::Layout const&) const override;
	void place_image(Window&, std::shared_ptr<Texture> const&, textures::Layout const&) const override;
	void fill_background(Window&, textures::Quad const&) const override;
	void solid_triangles(Window&, rust::Slice<textures::Vertex const>) const override;
	void triangles(Window&, Texture const&, rust::Slice<textures::Vertex const>) const override;
	void image_at(Window&, Texture const&, textures::Layout const&) const override;
	void paint_quad(Window&, Texture const&, textures::Quad const&) const override;
	void strips(Window&, Texture const&, rust::Slice<textures::Vertex const>, rust::Slice<notegraph::Strip const>) const override;
	void sprites(Window&, Texture const&, rust::Slice<dance::Sprite const>, rust::Slice<textures::Vertex const>) const override;
	float random_phase() const noexcept override;
	display::Transforms& layers(Window&) const noexcept override;
	void sync_layers(Window&, bool colorOnly) const noexcept override;
	rust::String translate(rust::Str) const override;
	rust::String title_case(rust::Str) const override;
	notegraph::TextTheme style(rust::Str name) const override;
	float text_lod() const override;
	float screen_height() const noexcept override;
	std::unique_ptr<notegraph::TextImage> render(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style,
		float factor, notegraph::TextSize& size, textures::Layout& area) const override;
	notegraph::TextSize measure(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style, float factor) const override;
};
