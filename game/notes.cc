#include "notes.hh"

#include "configuration.hh"

namespace {
	unsigned difficulty() { return config["game/difficulty"].ui(); }
}

double thresholdForFullScore() { return vocals::full(difficulty()); }
double thresholdForNonzeroScore() { return vocals::nonzero(difficulty()); }
