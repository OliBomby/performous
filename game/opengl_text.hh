#pragma once

#include "color.hh"
#include "performous-core/src/graph.rs.h"
#include "texture.hh"
#include <memory>
#include <string>
#include <vector>

/// Load custom fonts from current theme and data folders
void loadFonts();
float drawOption(Window&, notegraph::MenuLabels&, std::string const&, textures::Layout const& area);

/// themed svg texts (simple)
class SvgTxtThemeSimple {
public:
	SvgTxtThemeSimple(fs::path const& themeFile, float factor = 1.0f);
	/// renders text
	void render(std::string const& text);
	void renderBytes(rust::Slice<std::uint8_t const> bytes);
	/// draws texture
	void draw(Window&);
	/// gets dimensions
	textures::Layout& dimensions() { return m_text->area(); }

private:
	rust::Box<notegraph::Text> m_text;
};

/// themed svg texts
class SvgTxtTheme {
public:
	using Align = notegraph::Align;
	textures::Layout dimensions{};

	SvgTxtTheme(fs::path const& themeFile, float factor = 1.0f);
	/// draws text with alpha
	void draw(Window&, charts::VocalLine const& track, notegraph::Line const& line);
	/// draw text with alpha
	void draw(Window&, std::string const& text);
	void drawBytes(Window&, rust::Slice<std::uint8_t const> bytes);
	notegraph::TextSize measure(std::string const& text);
	/// sets highlight
	void setHighlight(fs::path const& themeFile);
	/// width
	float getWidth() const { return m_size.width; }
	float w() const { return m_size.width; }
	/// height
	float getHeight() const { return m_size.height; }
	float h() const { return m_size.height; }
	/// set align
	void setAlign(Align align) { m_text->set_align(align); }

private:
	rust::Box<notegraph::Text> m_text;
	notegraph::TextSize m_size{};
};
