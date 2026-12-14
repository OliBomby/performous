#pragma once

#include "song.hh"

#include <string>

namespace SongParserUtil {
	void reportCorrection(Song const& song, charts::Summary const& result, float low);

	// A later vocal can fail normalization. Keep diagnostics already
	// generated for the earlier singers in that case.
	template<class Import> void importVocals(Song& song, Import import) {
		rust::Vec<library::Adjustment> changes;
		auto log = [&] {
			for (auto const& c: changes) reportCorrection(song, c.summary, c.low);
		};
		try {
			import(changes);
		} catch (...) {
			log();
			throw;
		}
		log();
	}
	const std::string DUET_BOTH = "Both singers";	// FIXME
	void guessFiles(Song& song);
	void finishHeader(Song& song);
	void prepareNotes(Song& song);
}
