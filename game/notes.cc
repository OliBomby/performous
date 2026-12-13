#include "notes.hh"

#include "configuration.hh"
#include "util.hh"
#include "performous-core/src/vocals.rs.h"
#include <cmath>
#include <sstream>
#include <stdexcept>

Note::Note(): begin(getNaN()), end(getNaN()), phase(getNaN()), power(getNaN()), type(Note::Type::NORMAL), note(), notePrev() {}

namespace {
	vocals::Note scoringNote(Note const& n) {
		return {n.begin, n.end, n.note, static_cast<std::uint8_t>(n.type)};
	}
	unsigned difficulty() { return config["game/difficulty"].ui(); }
}

double Note::diff(double note, double n) { return vocals::pitch_difference(note, n); }
double Note::maxScore() const { return scoringNote(*this).maximum(); }
double Note::clampDuration(double b, double e) const { return scoringNote(*this).overlap(b, e); }
double Note::score(double n, double b, double e) const {
	return scoringNote(*this).score(n, b, e, type == Type::FREESTYLE ? 0 : difficulty());
}
double thresholdForFullScore() { return vocals::full(difficulty()); }
double thresholdForNonzeroScore() { return vocals::nonzero(difficulty()); }
float Note::powerFactor(double n) const {
	return scoringNote(*this).power(n, type == Type::FREESTYLE ? 0 : difficulty());
}

Duration::Duration(): begin(getNaN()), end(getNaN()) {}

DanceTrack::DanceTrack(std::string& description, Notes& notes) : description(description), notes(notes) {}

VocalTrack::VocalTrack(std::string name) : name(name) {reload();}

void VocalTrack::reload() {
	notes.clear();
	m_scoreFactor = 0.0;
	noteMin = std::numeric_limits<float>::max();
	noteMax = std::numeric_limits<float>::min();
	beginTime = endTime = getNaN();
}
