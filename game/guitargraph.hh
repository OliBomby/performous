#pragma once

#include "instrumentgraph.hh"
#include "3dobject.hh"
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
	struct Painter;

	// Media
	Texture m_tail;
	Texture m_tail_glow;
	Texture m_tail_drumfill;
	Texture m_flame;
	Texture m_flame_godmode;
	Texture m_tap; /// image for 2d HOPO note cap
	Texture m_neckglow; /// image for the glow from the bottom of the neck
	Object3d m_fretObj; /// 3d object for regular note
	Object3d m_tappableObj; /// 3d object for the HOPO note cap
	std::unique_ptr<Texture> m_neck;
	std::optional<rust::Box<textures::Prefetch>> m_alternateNeck;
	std::unique_ptr<SvgTxtThemeSimple> m_scoreText;
	std::unique_ptr<SvgTxtThemeSimple> m_streakText;

	// Flags
	bool m_drums; /// are we using drums?

	// Track stuff
	int currentLevel() const override { return static_cast<int>(m_session->game().state().level); }
	bool selectLevel(int level) override;
	void finalizeTrackChange() override;
	void resetPerformance() override { m_session->rejoin(); }

	// Graphics functions
	void drawNeckStuff(double time);  ///< Anything in neck coordinates
	void drawInfo(double time);
	// Gameplay rules and scoring
	rust::Box<instrument::BandSession> m_session;
};
