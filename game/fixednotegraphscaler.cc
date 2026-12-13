#include "fixednotegraphscaler.hh"

void FixedNoteGraphScaler::initialize(VocalTrack const& vocal) {
	INoteGraphScaler::initialize(vocal);
	m_dimension = notegraph::scale({notes.data(), notes.size()}, vocal.noteMin, vocal.noteMax, 0.0, false);
}

NoteGraphDimension FixedNoteGraphScaler::calculate(VocalTrack const&, Notes::const_iterator const&, double) const {
	return m_dimension;
}
