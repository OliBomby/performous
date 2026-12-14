#pragma once

#include <vector>

#include "game.hh"
#include "audio.hh"
#include "animvalue.hh"
#include "notes.hh"
#include "playevent.hh"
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

/// Represents popup messages
class Popup {
  public:
	/// Constructor
	Popup(std::string msg, Color c, double speed, SvgTxtThemeSimple* popupText, std::string info = "", SvgTxtTheme* infoText = nullptr):
	  m_msg(msg), m_color(c), m_anim(AnimValue(0.0, speed)), m_popupText(popupText), m_info(info), m_infoText(infoText)
	{
		m_anim.setTarget(1.0, false);
	}
	/// Draw the popup
	/// Returns false if it is expired
	bool draw(Window& window) {
		double anim = m_anim.get();
		if (anim <= 0.0 || !m_popupText) return false;
		auto frame = instrument::popup(anim);
		m_color.a = frame.alpha;
		ColorTrans color(window, m_color);
		m_popupText->render(m_msg);
		{
			Transform trans(window, display::translation(0.0f, 0.0f, frame.depth));
			m_popupText->dimensions().center(frame.y).middle().stretch(0.2f, 0.2f);
			m_popupText->draw(window);
		}
		if (m_info != "" && m_infoText) {
			m_infoText->dimensions.screenBottom(-0.02f).middle(-0.12f);
			m_infoText->draw(window, m_info);
		}
		if (frame.reverse) m_anim.setTarget(0.0, true);
		return true;
	}
  private:
	std::string m_msg;  /// Popup text
	Color m_color;  /// Color
	AnimValue m_anim;  /// Animation timer
	SvgTxtThemeSimple* m_popupText;  /// Font for popup
	std::string m_info;  /// Text to show in the bottom
	SvgTxtTheme* m_infoText;  /// Font for the additional text
};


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
	void position(float cx, float width) { m_cx.setTarget(cx); m_width.setTarget(width); }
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
	AnimValue m_cx, m_width; /// controls horizontal position and width smoothly
	typedef std::vector<Popup> Popups;
	Popups m_popups;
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
