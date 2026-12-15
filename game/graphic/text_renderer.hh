#pragma once

#include "performous-core/src/graph.rs.h"

struct TextRenderer final: notegraph::Painter {
	notegraph::TextTheme option_style(bool instrument, float& factor) const override;
	std::unique_ptr<notegraph::TextImage> render(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style,
		float factor, notegraph::TextSize& size, textures::Layout& area) const override;
	notegraph::TextSize measure(rust::Slice<std::uint8_t const> bytes, notegraph::TextTheme const& style, float factor) const override;
};
