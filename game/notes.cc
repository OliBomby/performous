#include "notes.hh"

#include "configuration.hh"
#include "util.hh"
#include <limits>
#include <utility>

namespace {
	unsigned difficulty() { return config["game/difficulty"].ui(); }
}

double thresholdForFullScore() { return vocals::full(difficulty()); }
double thresholdForNonzeroScore() { return vocals::nonzero(difficulty()); }

VocalTrack::VocalTrack(std::string name) : name(std::move(name)) { reload(); }

void VocalTrack::dropNotes() {
	line = {};
	highlights.notes.clear();
}

void VocalTrack::reload() {
	dropNotes();
	m_scoreFactor = 0.0;
	noteMin = std::numeric_limits<float>::max();
	noteMax = std::numeric_limits<float>::min();
	beginTime = endTime = getNaN();
}
