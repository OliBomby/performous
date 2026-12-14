#pragma once

#include "inotegraphscaler.hh"

class DynamicNoteGraphScaler : public INoteGraphScaler {
public:
	~DynamicNoteGraphScaler() = default;

	NoteGraphDimension calculate(VocalTrack const&, std::size_t, double time) const override;
};
