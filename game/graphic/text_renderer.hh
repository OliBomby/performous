#pragma once

#include "size.hh"
#include "opengl_text.hh"
#include <string>
#include <string_view>

class TextRenderer {
public:
	OpenGLText render(std::string_view, const TextStyle&, float factor);
	Size measure(const std::string&, const TextStyle&, float factor);
};
