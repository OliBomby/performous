#pragma once

#include "performous-core/src/graph.rs.h"

struct TextRenderer final: notegraph::Painter {
	std::shared_ptr<Texture> image(rust::Str name) const override;
	notegraph::TextTheme style(rust::Str name) const override;
	float text_lod() const override;
	float screen_height() const noexcept override;
	std::unique_ptr<notegraph::TextImage> render(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style,
		float factor, notegraph::TextSize& size, textures::Layout& area) const override;
	notegraph::TextSize measure(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style, float factor) const override;
};
