#pragma once

#include "song.hh"
#include "performous-core/src/database.rs.h"
#include "performous-core/src/catalog.rs.h"

namespace catalog {
	inline Text const& locale() noexcept { return chartLocale(); }

	// Only the desktop mutates a live chart. These calls run before its
	// first publication or under the browser lock for an existing chart.
	inline void linkSong(SongIndex const& songs, SongPtr const& song) {
		auto broken = songs.link(song, locale());
		song->broken = broken;
	}

	inline void markBroken(SongIndex const& songs, SongPtr const& song, bool broken) {
		if (!song) return;
		song->broken = broken;
		songs.set_broken(song, broken);
	}
}
