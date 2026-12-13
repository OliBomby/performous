#include "color.hh"
#include "graphic/glmath.hh"
#include "log.hh"

#include "performous-core/src/graph.rs.h"
#include <string>

std::istream& operator>>(std::istream& is, Color& color) {
	std::string str;
	is >> str;
	color = Color(str);
	return is;
}

Color::Color(std::string const& str) {
	auto parsed = notegraph::color(str);
	if (!parsed.known) SpdLogger::warn(LogSystem::IMAGE, "Unknown color: {}; using magenta to highlight.", str);
	auto const& c = parsed.channels;
	*this = Color(c[0], c[1], c[2], c[3]);
}

glmath::vec4 Color::linear() const {
	return a * glmath::vec4(r, g, b, 1.0f);
}

bool Color::operator==(Color const& other) const {
	return r == other.r && g == other.g && b == other.b && a == other.a;
}

bool Color::operator!=(Color const& other) const {
	return !operator==(other);
}
