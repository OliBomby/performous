#include "musicalscale.hh"
#include "util.hh"
#include "performous-core/src/vocals.rs.h"

#include <fmt/format.h>

#include <stdexcept>

MusicalScale& MusicalScale::clear() { m_freq = m_note = getNaN(); return *this; }

MusicalScale& MusicalScale::setFreq(double freq) {
	m_freq = freq;
	m_note = vocals::frequency_to_note(freq, m_baseFreq);
	return *this;
}

MusicalScale& MusicalScale::setNote(double note) {
	m_note = note;
	m_freq = vocals::note_to_frequency(note, m_baseFreq);
	return *this;
}

float MusicalScale::getNoteId() const {
	if (!isValid()) throw std::logic_error("MusicalScale::getNoteId must only be called on valid notes.");
	return static_cast<float>(std::round(m_note));
}

// NOTE: Only C major scale is currently implemented.

static const char* const noteNames[12] = {"C ","C#","D ","D#","E ","F ","F#","G ","G#","A ","A#","B "};
static const unsigned noteLines[12] = { 0, 0, 1, 1, 2, 3, 3, 4, 4, 5, 5, 6 };

std::string MusicalScale::getStr() const {
	if (!isValid()) return std::string();
	return fmt::format("{} {} Hz", noteNames[getNum()], round(m_freq));
}

unsigned MusicalScale::getNoteLine() const {
	return static_cast<unsigned>((getOctave() - 4) * 7 + static_cast<int>(noteLines[getNum()]));
}

bool MusicalScale::isSharp() const {
	return noteNames[getNum()][1] == '#';  // Uses the second character of noteNames!
}
