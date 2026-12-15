#pragma once

#include "size.hh"
#include "opengl_text.hh"
#include <string>
#include <string_view>

class TextRenderer {
public:
	OpenGLText render(std::string_view, notegraph::TextTheme&, float factor);
	Size measure(const std::string&, notegraph::TextTheme&, float factor);
};
