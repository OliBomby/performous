#pragma once

#include "color.hh"
#include "performous-core/src/graph.rs.h"
#include "texture.hh"
#include "graphic/size.hh"
#include <memory>
#include <string>
#include <vector>

/// Load custom fonts from current theme and data folders
void loadFonts();

/// this class will enable to create a texture from a themed text structure
/** it will not cache any data (class using this class should)
 * it provides size of the texture are drawn (x,y)
 * it provides size of the texture created (x_power_of_two, y_power_of_two)
 */
class OpenGLText {
public:
	OpenGLText(std::unique_ptr<Texture> texture, float width, float height);

	/// draws area
	void draw(Window&, textures::Layout const& dim);
	/// draws full texture
	void draw(Window&);
	float getWidth() const { return m_width; }
	float getHeight() const { return m_height; }
	/// @returns dimension of texture
	textures::Layout& dimensions() { return m_texture->dimensions; }

private:
	std::unique_ptr<Texture> m_texture;
	float m_width;
	float m_height;
};

/// themed svg texts (simple)
class SvgTxtThemeSimple {
public:
	SvgTxtThemeSimple(fs::path const& themeFile, float factor = 1.0f);
	/// renders text
	void render(std::string const& text);
	/// draws texture
	void draw(Window&);
	/// gets dimensions
	textures::Layout& dimensions() { return m_opengl_text->dimensions(); }

private:
	std::unique_ptr<OpenGLText> m_opengl_text;
	std::string m_cache_text;
	notegraph::TextTheme m_text;
	float m_factor;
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
	Size measure(std::string const& text);
	/// sets highlight
	void setHighlight(fs::path const& themeFile);
	/// width
	float getWidth() const { return m_texture_width; }
	float w() const { return m_texture_width; }
	/// height
	float getHeight() const { return m_texture_height; }
	float h() const { return m_texture_height; }
	/// set align
	void setAlign(Align align) { m_align = align; }

private:
	void drawRun(Window&, bool changed);
	notegraph::TextRun m_run{};
	std::vector<OpenGLText> m_opengl_text;
	Align m_align;
	float m_factor;
	float m_texture_width;
	float m_texture_height;
	notegraph::TextTheme m_textstyle;
	Color m_highlightFill;
	Color m_highlightStroke;
};
