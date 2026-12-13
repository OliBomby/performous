#pragma once

#include "performous-core/src/dance.rs.h"
#include "notes.hh"
#include "playevent.hh"
#include "util.hh"

#include <cmath>
#include <utility>
#include <vector>

/// Gameplay rules and scoring of dance tracks, without graphics, audio or config.
/// Feed it the song time and the panel presses; it reports what happened through a Listener.
class DanceEngine {
  public:
	static constexpr double maxTolerance = 0.15; // Maximum error in seconds
	/// Points of a hit, from its error from a perfect hit (in seconds)
	static double points(double error);
	/// Accuracy [0, 1] of a hit, from its error (in seconds)
	static double accuracy(double error) { return dance::accuracy(error); }

	/// Notifications of what happened, for popups and for hiding idle players
	struct Listener {
		virtual ~Listener() = default;
		virtual void onStop() {} ///< The song entered a stop
		virtual void onBigStreak(int /*streak*/) {}
		virtual void onNotePassed(double /*time*/) {} ///< A note left the timing window, hit or not
	};
	/// Options read from the configuration
	struct Settings {
		bool missPenalty = false; ///< game/instrument_miss_penalty
	};
	using Stops = std::vector<std::pair<double, double>>; ///< Song::Stops: time and duration, in chart time

	DanceEngine(Listener& listener, Stops const& stops);

	/// Select the notes to play (a track and difficulty)
	void setNotes(Notes const& notes);
	/// Reset what InstrumentGraph::unjoin() resets
	void resetScore();

	// Call these once per frame, in this order: beginFrame, input for each panel press or release, update
	/// Start a frame at a song time: apply the stops and score the notes that have left their window.
	/// Returns the chart time that the other calls take (the song stands still in stops).
	double beginFrame(double songTime);
	void input(double time, unsigned panel, bool pressed);
	void update(double time);

	// State
	Settings settings;
	dance::Dance const& core() const { return *m_core; }
	auto notes() const { return m_core->steps(); }
	double getNotesBeginTime() const {
		auto steps = notes();
		return steps.empty() ? getInf() : steps.front().begin;
	}
	bool pressed(unsigned panel) const { return m_core->pressed(panel); }
	double score() const { return m_core->score().points; }
	double scoreFactor() const { return m_core->factor(); }
	int streak() const { return m_core->score().streak; }
	int longestStreak() const { return m_core->score().longest; }

  private:
	Listener& m_listener;
	rust::Box<dance::Dance> m_core;
};
