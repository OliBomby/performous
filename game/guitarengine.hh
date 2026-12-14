#pragma once

#include "controllers.hh"
#include "notes.hh"
#include "playevent.hh"

#include <algorithm>
#include <cstdlib>
#include <functional>
#include <map>
#include <vector>

#include "performous-core/src/guitar.rs.h"

/// Gameplay rules and scoring of guitar, bass and drums tracks, without graphics, audio or config.
/// Feed it the song time and input events; it reports what happened through a Listener.
class GuitarEngine {
  public:
	enum class Difficulty : int {
		KIDS,     // Kids
		SUPAEASY, // Easy
		EASY,     // Medium
		MEDIUM,   // Hard
		AMAZING,  // Expert
		COUNT
	};
	static constexpr double maxTolerance = 0.15; // Maximum error in seconds
	static unsigned basePitch(Difficulty level);
	/// Does the track have notes for this difficulty level?
	static bool hasDifficulty(instrument::Part const& track, Difficulty level);

	/// Notifications of what happened, mostly for sound and visual effects
	struct Listener {
		virtual ~Listener() = default;
		virtual void onMiss(int /*fret*/) {} ///< Play a fail sample; fret < 0 means any
		virtual void onFlame(unsigned /*fret*/) {}
		virtual void onDrumKick() {}
		virtual void onErrorMeter(double /*error*/) {} ///< Signed timing error of a hit, in seconds
		virtual void onStarpowerActivated() {}
		virtual void onSoloEnded(unsigned /*percent*/) {}
		virtual void onBigStreak(int /*streak*/) {}
		virtual void onChordPassed(double /*time*/) {}
	};
	/// Options read from the configuration
	using Settings = instrument::Settings;

	GuitarEngine(Listener& listener, bool drums, bool proMode, bool songHasBRE);

	/// Select the chords of a track and difficulty. Returns false (and keeps the current level) if unusable.
	bool setDifficulty(instrument::Part const& track, Difficulty level);
	/// Reset what InstrumentGraph::unjoin() resets
	void resetScore();

	// Call these once per frame, in this order: beginFrame, setPressed/input for each event, update
	void beginFrame(double time);
	void setPressed(unsigned num, bool pressed) { m_core->set_pressed(num, pressed); } ///< Guitar frets held: num = fret + 1
	void input(double time, input::InputEvent const& ev);
	void update(double time);

	// State
	Settings settings{};
	instrument::Guitar const& core() const { return *m_core; }
	/// Random part (0..1) of the whammy value, replaceable so that a recorded game can be replayed exactly
	std::function<double()> whammyNoise = [] { return std::rand() / double(RAND_MAX); };
	Difficulty difficulty() const { return static_cast<Difficulty>(m_core->state().level); }
	auto chords() const { return m_core->chords(); }
	auto solos() const { return m_core->solos(); }
	auto drumfills() const { return m_core->fills(); }
	auto drumfillIt() const { return drumfills().begin() + static_cast<std::ptrdiff_t>(m_core->fill_index()); }
	double getNotesBeginTime() const { return chords().empty() ? getInf() : chords().front().begin; }
	bool pressed(unsigned num) const { return m_core->pressed(num); }
	bool solo() const { return m_core->state().solo; }
	bool canActivateStarpower() const { return m_core->can_activate(); }
	double starpower() const { return m_core->starpower(); }
	double correctness() const { return m_core->correctness(); }
	double score() const { return m_core->state().score; }
	double scoreFactor() const { return m_core->state().factor; }
	double starmeter() const { return m_core->state().meter; }
	int streak() const { return m_core->state().streak; }
	int longestStreak() const { return m_core->state().longest; }
	double whammy() const { return m_core->state().whammy; }
	bool proMode() const { return m_proMode; }

  private:
	void notify(rust::Slice<instrument::Notification const> effects);
	Listener& m_listener;
	bool m_drums;
	bool m_proMode;
	rust::Box<instrument::Guitar> m_core;
};
