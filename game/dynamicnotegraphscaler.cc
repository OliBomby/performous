#include "dynamicnotegraphscaler.hh"

NoteGraphDimension DynamicNoteGraphScaler::calculate(VocalTrack const& vocal, std::size_t first, double time) const {
	if (first >= notes.size()) return {vocal.noteMax, vocal.noteMax, vocal.noteMin, vocal.noteMin};
	return notegraph::scale({notes.data() + first, notes.size() - first}, vocal.noteMin, vocal.noteMax, time, true);
}
