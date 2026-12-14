#pragma once

#include "inotegraphscaler.hh"

class FixedNoteGraphScaler : public INoteGraphScaler {
public:
    ~FixedNoteGraphScaler() = default;

    void initialize(VocalTrack const&) override;
    NoteGraphDimension calculate(VocalTrack const&, std::size_t, double time) const override;

private:
    NoteGraphDimension m_dimension;
};
