#pragma once

#include "song.hh"

#include <string>

namespace charts { struct Voice; struct Metadata; }

namespace SongParserUtil {
	void importMetadata(Song& song, charts::Metadata const& meta);
	void importNotes(Song const& song, VocalTrack& track, charts::Voice& voice);
	const std::string DUET_P2 = "Duet singer";	// FIXME
	const std::string DUET_BOTH = "Both singers";	// FIXME
	void initialBPM(Song& song, float bpm, double gap);
	void guessFiles(Song& song);
	void finishHeader(Song& song);
	void prepareNotes(Song& song);
}
