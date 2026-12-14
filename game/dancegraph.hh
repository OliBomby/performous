#pragma once

#include "performous-core/src/dance.rs.h"
#include "instrumentgraph.hh"

class Song;

/// handles drawing of notes
class DanceGraph: public InstrumentGraph {
  public:
	/// constructor
	DanceGraph(Game &game, Audio& audio, Song const& song, input::Claim dev);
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

	// Drawing
	void drawNote(dance::RenderedArrow const& note);
	void drawInfo(Dimensions dimensions);
	void drawArrow(dance::Sprite const& sprite, Texture& texture);

	dance::Layout m_layout{};
	dance::Scene m_scene;

	rust::Box<dance::Session> m_session;
	void onStop();
	void onBigStreak(int streak);

	// Textures
	Texture m_beat;
	Texture m_arrows;
	Texture m_arrows_cursor;
	Texture m_arrows_hold;
	Texture m_mine;
};
