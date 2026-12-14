#pragma once

#include "instrumentgraph.hh"
#include "3dobject.hh"
#include "guitarengine.hh"

#include <cstdint>

class Song;

/// handles drawing of notes and waves
class GuitarGraph: public InstrumentGraph, private GuitarEngine::Listener {
  public:
	/// constructor
	GuitarGraph(Game &game, Audio& audio, Song const& song, input::Claim dev, int number);
	/** draws GuitarGraph
	 * @param time at which time to draw
	 */
	void draw(double time) override;
	void engine() override;
	double getWhammy() const override { return m_engine.whammy(); }
	unsigned getScore() const override { return instrument::displayed_score(m_engine.score(), m_engine.scoreFactor()); }
	double correctness() const override { return m_engine.correctness(); }
	bool canSaveReport() const override { return true; }
	void saveReport() override;

  private:
	bool canActivateStarpower() const { return m_engine.canActivateStarpower(); }
	// GuitarEngine::Listener
	void onMiss(int fret) override;
	void onFlame(unsigned fret) override;
	void onDrumKick() override;
	void onErrorMeter(double error) override;
	void onStarpowerActivated() override;
	void onSoloEnded(unsigned percent) override;
	void onBigStreak(int streak) override;
	void onChordPassed(double time) override;

	// Reuse geometry buffers between frames.
	rust::Vec<instrument::Fret> m_visible;
	rust::Vec<textures::Vertex> m_vertices;
	rust::Vec<instrument::TailRow> m_strip;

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
	using Difficulty = GuitarEngine::Difficulty;
	int currentLevel() const override { return to_underlying(m_engine.difficulty()); }
	bool selectLevel(int level) override;
	void finalizeTrackChange() override;
	void resetPerformance() override { m_engine.resetScore(); m_recorder->rejoin(); }

	// Graphics functions
	void drawNeckStuff(double time);  ///< Anything in neck coordinates
	void drawNotes(double time);  ///< Frets etc.
	void drawBar(double time, float h);
	void drawNote(unsigned fret, Color, double tBeg, double tEnd, float whammy = 0.0f, bool tappable = false, bool hit = false, double hitAnim = 0.0, double releaseTime = 0.0);
	void drawDrumfill(double tBeg, double tEnd);
	void drawInfo(double time);
	float getFretX(unsigned fret) { return instrument::fret_x(fret, m_drums, m_menu.lefty); }
	float neckWidth() const; ///< Get the currently effective neck width (0.5 or less)
	// Gameplay rules and scoring
	GuitarEngine m_engine;

	rust::Box<instrument::Effects> m_effects = instrument::new_effects();
	rust::Box<recording::Recorder> m_recorder = recording::recorder();
};
