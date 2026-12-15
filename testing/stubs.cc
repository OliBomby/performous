// The headless desktop tests link without configuration.cc or the GL renderer.
#include "configuration.hh"
#include "instruments.hh"

#include <stdexcept>

Config config;

std::unique_ptr<instrument::Primitives> instrument::primitives() {
	throw std::logic_error("unexpected GL instrument batch in a headless test");
}
