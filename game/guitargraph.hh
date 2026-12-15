#pragma once

#include "instrumentgraph.hh"
#include "performous-core/src/guitar.rs.h"

#include <cstdint>

#include "song_fwd.hh"

/// handles drawing of notes and waves
class GuitarGraph: public InstrumentGraph {
  public:
	/// constructor
	GuitarGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev, int number);
	/** draws GuitarGraph
	 * @param time at which time to draw
	 */
	void draw(double time) override;
	void engine() override;
	double getWhammy() const override { return m_session->game().state().whammy; }
	unsigned getScore() const override { return m_session->displayed_score(); }
	double correctness() const override { return m_session->game().correctness(); }
	bool canSaveReport() const override { return true; }
	void saveReport() override;

  private:
	bool m_drums;
	rust::Box<instrument::Neck> m_neck;
	std::optional<rust::Box<textures::Prefetch>> m_alternateNeck;

	// Track stuff
	int currentLevel() const override { return static_cast<int>(m_session->game().state().level); }
	bool selectLevel(int level) override;
	void finalizeTrackChange() override;
	void resetPerformance() override { m_session->rejoin(); }

	// Gameplay rules and scoring
	rust::Box<instrument::BandSession> m_session;
};
