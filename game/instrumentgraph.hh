#pragma once

#include <vector>

#include "game.hh"
#include "audio.hh"
#include "notes.hh"
#include "controllers.hh"
#include "texture.hh"
#include "opengl_text.hh"
#include "graphic/glutil.hh"
#include "screen.hh"
#include "fs.hh"
#include "util.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

#include "performous-core/src/recording.rs.h"
#include "performous-core/src/instrument.rs.h"

#include <cstdint>

class Audio;
class Game;
class Song;
class ThemeInstrumentMenu;

class InstrumentGraph {
public:
	/// Constructor
	InstrumentGraph(Game &game, Audio& audio, Song const& song, input::Claim dev);
	/// Virtual destructor
	virtual ~InstrumentGraph();

	// Interface functions
	virtual void draw(double time) = 0;
	virtual void engine() = 0;
	virtual void process(input::InputEvent const&) {}
	std::string getTrack() const;
	std::string getDifficultyString() const;
	std::string getModeId() const;
	void changeTrack(int dir = 1);
	void changeDifficulty(int dir = 1);

	// General shared functions
	bool dead() const { return m_player.dead(); }
	void setupPauseMenu();
	virtual bool canSaveReport() const { return false; } ///< Can this player's game be saved for a bug report?
	virtual void saveReport() {}
	void doUpdates();
	void drawMenu();
	void toggleMenu(int forcestate = -1); // 0 = close, 1 = open, -1 = auto/toggle
	void togglePause(int);
	void quit(int);
	void unjoin();

	// General getters
	bool joining(double time) const { return m_player.joining(time); }
	bool ready() const { return m_player.ready; };
	bool menuOpen() const { return m_menu.nav.open; }
	void position(float cx, float width) { m_overlay->position(cx, width); }
	virtual double correctness() const { return 1.0; }
	virtual unsigned getScore() const = 0;
	input::DevType getGraphType() const { return m_dev.device; }
	virtual double getWhammy() const { return 0; }
	bool isKeyboard() const { return m_dev.source.kind == input::SourceType::KEYBOARD; }

  protected:
	// Core stuff
	Game& m_game;
	Audio& m_audio;
	Song const& m_song;
	input::Claim m_dev;
	rust::Box<instrument::Overlay> m_overlay = instrument::overlay();
	instrument::Panel m_menu;
	Dimensions m_menuDimensions;

	rust::Box<instrument::Tracks> m_tracks;
	virtual int currentLevel() const = 0;
	virtual bool selectLevel(int level) = 0;
	virtual void finalizeTrackChange() = 0;
	virtual void resetPerformance() = 0;
	void setTrack(std::string const& name);
	bool selectDifficulty(instrument::Search search, int delta = 0);
	void setupJoinMenu();
	std::string leftyComment() const;
	void updateJoinMenu();
	void adjustSelection();

	// Shared functions for derived classes
	void drawPopups();
	void onBigStreak(int streak);
	instrument::Route route(input::InputEvent const& event, double time);
	void applyMenu(instrument::Route const& route);
	void handleCountdown(double time, double beginTime);
	/// Save a game report and tell the player where.
	void writeReport(recording::Recorder const& recorder, fs::path const& notesFile,
		recording::Options options);

	// Media
	Texture m_button;
	Texture m_arrow_up;
	Texture m_arrow_down;
	Texture m_arrow_left;
	Texture m_arrow_right;
	SvgTxtTheme m_text;
	std::unique_ptr<SvgTxtThemeSimple> m_popupText;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;

	// Misc counters etc.
	unsigned m_pads; /// how many panels the current gaming mode uses
	instrument::Participation m_player;
};
