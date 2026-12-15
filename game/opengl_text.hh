#pragma once

#include "color.hh"
#include "graphic/text_renderer.hh"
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
