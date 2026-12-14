#pragma once

#include "size.hh"
#include "opengl_text.hh"
#include <string>

class TextRenderer {
public:
	OpenGLText render(const std::string&, const TextStyle&, float factor);
	Size measure(const std::string&, const TextStyle&, float factor);
};
