#pragma once

#include "performous-core/src/dance.rs.h"
#include "instrumentgraph.hh"

#include "song_fwd.hh"

/// handles drawing of notes
class DanceGraph: public InstrumentGraph {
  public:
	/// constructor
	DanceGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev);
	/** draws DanceGraph
	 * @param time at which time to draw
	 */
	void draw(double time) override;
	void engine() override;
	unsigned getScore() const override { return m_session->displayed_score(); }
	bool canSaveReport() const override { return true; }
	void saveReport() override;

  private:
	// Difficulty & mode selection
	int currentLevel() const override { return static_cast<int>(m_session->level()); }
	bool selectLevel(int level) override;
	void finalizeTrackChange() override;
	void resetPerformance() override { m_session->rejoin(); }

	rust::Box<dance::Session> m_session;
	rust::Box<dance::Lane> m_lane;
	void onStop();
};
