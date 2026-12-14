#pragma once

#include "danceengine.hh"
#include "instrumentgraph.hh"

class Song;

/// handles drawing of notes
class DanceGraph: public InstrumentGraph, private DanceEngine::Listener {
  public:
	/// constructor
	DanceGraph(Game &game, Audio& audio, Song const& song, input::DevicePtr dev);
	/** draws DanceGraph
	 * @param time at which time to draw
	 */
	void draw(double time) override;
	void engine() override;
	unsigned getScore() const override { return instrument::displayed_score(m_engine.score(), m_engine.scoreFactor()); }
	bool canSaveReport() const override { return true; }
	void saveReport() override;

  private:
	// Difficulty & mode selection
	int currentLevel() const override { return to_underlying(m_level); }
	bool selectLevel(int level) override;
	void finalizeTrackChange() override;
	void resetPerformance() override { m_engine.resetScore(); m_recorder->rejoin(); }
	DanceDifficulty m_level;

	// Drawing
	void drawBeats(double time);
	void drawNote(dance::Step const& note, dance::Arrow const& arrow, double time);
	void drawInfo(double time, Dimensions dimensions);
	void drawArrow(int panel, Texture& tex, bool hold = false);

	dance::Layout m_layout{};
	rust::Box<dance::View> m_view = dance::new_view();
	rust::Vec<dance::Arrow> m_visible;
	rust::Vec<textures::Vertex> m_beats;
	glutil::danceNoteUniforms m_uniforms;

	// DanceEngine::Listener
	void onStop() override;
	void onBigStreak(int streak) override;
	void onNotePassed(double time) override;

	DanceEngine m_engine; /// gameplay rules and scoring

	// Textures
	Texture m_beat;
	Texture m_arrows;
	Texture m_arrows_cursor;
	Texture m_arrows_hold;
	Texture m_mine;

	// Misc
	rust::Box<recording::Recorder> m_recorder = recording::recorder();
};
