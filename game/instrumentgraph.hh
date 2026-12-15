#pragma once

#include <array>
#include <vector>

#include "game.hh"
#include "instruments.hh"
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

class InstrumentGraph: public sing::InstrumentView {
public:
	/// Constructor
	InstrumentGraph(Game &game, Audio& audio, Song const& song, input::Claim dev);
	/// Virtual destructor
	~InstrumentGraph() override;

	// Interface functions
	virtual void draw(double time) override = 0;
	virtual void engine() override = 0;
	virtual void process(input::InputEvent const&) {}
	std::string getTrack() const;
	std::string getDifficultyString() const;
	rust::String trackLabel() const override { return getTrack(); }
	rust::String modeTitle() const override;
	void changeTrack(int dir = 1);
	void changeDifficulty(int dir = 1);

	// General shared functions
	bool dead() const override { return m_player.dead(); }
	void setupPauseMenu();
	virtual bool canSaveReport() const { return false; } ///< Can this player's game be saved for a bug report?
	virtual void saveReport() {}
	void doUpdates();
	void drawMenu() override;
	void closeMenu() override { m_menu.nav.open = false; }
	void togglePause(int);
	void quit(int);
	void unjoin();

	// General getters
	bool joining(double time) const override { return m_player.joining(time); }
	bool ready() const { return m_player.ready; };
	bool menuOpen() const override { return m_menu.nav.open; }
	void position(float cx, float width) override { m_overlay->position(cx, width); }
	virtual double correctness() const override { return 1.0; }
	virtual unsigned getScore() const override = 0;
	input::DevType getGraphType() const override { return m_dev.device; }
	virtual double getWhammy() const override { return 0; }
	bool isKeyboard() const { return m_dev.source.kind == input::SourceType::KEYBOARD; }

  protected:
	// Core stuff
	Game& m_game;
	Audio& m_audio;
	Song const& m_song;
	input::Claim m_dev;
	rust::Box<instrument::Overlay> m_overlay = instrument::overlay();
	instrument::Panel m_menu;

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
	// Same order as the four arrow values of instrument::MarkKind.
	std::array<Texture, 4> m_arrows;
	SvgTxtTheme m_text;
	std::unique_ptr<SvgTxtThemeSimple> m_popupText;
	std::unique_ptr<ThemeInstrumentMenu> m_menuTheme;

	// Misc counters etc.
	unsigned m_pads; /// how many panels the current gaming mode uses
	instrument::Participation m_player;
};
