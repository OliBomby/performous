#pragma once

#include "notes.hh"
#include "performous-core/src/graph.rs.h"

#include <memory>

using NoteGraphDimension = notegraph::Range;

struct INoteGraphScaler {
	virtual ~INoteGraphScaler() = default;
	virtual void initialize(VocalTrack const& vocal) {
		notes.clear();
		notes.reserve(vocal.notes.size());
		for (auto const& n: vocal.notes)
			notes.push_back({n.begin, n.end, n.note, n.notePrev, n.type == Note::Type::SLEEP});
	}
	virtual NoteGraphDimension calculate(VocalTrack const&, Notes::const_iterator const&, double time) const = 0;
	std::vector<notegraph::Note> notes;
};

using NoteGraphScalerPtr = std::shared_ptr<INoteGraphScaler>;
