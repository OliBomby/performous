#pragma once

#include "notes.hh"
#include "performous-core/src/graph.rs.h"

#include <memory>

using NoteGraphDimension = notegraph::Range;

struct INoteGraphScaler {
	virtual ~INoteGraphScaler() = default;
	virtual void initialize(VocalTrack const& vocal) {
		notes = notegraph::chart({vocal.line.notes.data(), vocal.line.notes.size()});
	}
	virtual NoteGraphDimension calculate(VocalTrack const&, std::size_t, double time) const = 0;
	rust::Vec<notegraph::Note> notes;
};

using NoteGraphScalerPtr = std::shared_ptr<INoteGraphScaler>;
