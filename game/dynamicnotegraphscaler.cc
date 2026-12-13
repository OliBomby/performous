#include "dynamicnotegraphscaler.hh"

NoteGraphDimension DynamicNoteGraphScaler::calculate(VocalTrack const& vocal, Notes::const_iterator const& current, double time) const {
	auto first = static_cast<size_t>(current - vocal.notes.begin());
	if (first >= notes.size()) return {vocal.noteMax, vocal.noteMax, vocal.noteMin, vocal.noteMin};
	return notegraph::scale({notes.data() + first, notes.size() - first}, vocal.noteMin, vocal.noteMax, time, true);
}
