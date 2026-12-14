#include "dynamicnotegraphscaler.hh"

NoteGraphDimension DynamicNoteGraphScaler::calculate(VocalTrack const& vocal, std::size_t first, double time) const {
	if (first >= notes.size()) return {vocal.high, vocal.high, vocal.low, vocal.low};
	return notegraph::scale({notes.data() + first, notes.size() - first}, vocal.low, vocal.high, time, true);
}
