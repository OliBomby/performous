#pragma once

#include "animvalue.hh"
#include "controllers.hh"
#include "notes.hh"
#include "playevent.hh"

#include <algorithm>
#include <cstdlib>
#include <functional>
#include <map>
#include <vector>

#include "performous-core/src/guitar.rs.h"
#include <array>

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
	static constexpr float drumfill_min_rate = 6.0; // The rate of hits per second required to complete a drum fill
	// The visible part of the neck. Some rules use the same window (see updateLookahead).
	static constexpr float past = -0.2f; // Relative time from cursor that is considered past (out of screen)
	static constexpr float future = 1.5f; // Relative time from cursor that is considered future (out of screen)
	static unsigned basePitch(Difficulty level);
	static char const* difficultyName(Difficulty level); ///< Untranslated
	/// Does the track have notes for this difficulty level?
	static bool hasDifficulty(InstrumentTrack const& track, Difficulty level);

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
	struct Settings {
		bool missPenalty = false; ///< game/instrument_miss_penalty
		unsigned missVolumePercent[static_cast<int>(Difficulty::COUNT)] = {}; ///< audio/miss_volume_*
	};

	GuitarEngine(Listener& listener, bool drums, bool proMode, bool songHasBRE);

	/// Select the chords of a track and difficulty. Returns false (and keeps the current level) if unusable.
	bool setDifficulty(InstrumentTrack const& track, Difficulty level);
	/// Reset what InstrumentGraph::unjoin() resets
	void resetScore();

	// Call these once per frame, in this order: beginFrame, setPressed/input for each event, update
	void beginFrame(double time);
	void setPressed(unsigned num, bool pressed) { m_core->set_pressed(num, pressed); } ///< Guitar frets held: num = fret + 1
	void input(double time, input::Event ev);
	void update(double time);

	// State
	Settings settings;
	void visible(double time, rust::Vec<instrument::Fret>& out) const { m_core->visible(time, out); }
	/// Random part (0..1) of the whammy value, replaceable so that a recorded game can be replayed exactly
	std::function<double()> whammyNoise = [] { return std::rand() / double(RAND_MAX); };
	Difficulty difficulty() const { return static_cast<Difficulty>(m_core->state().level); }
	auto chords() const { return m_core->chords(); }
	auto solos() const { return m_core->solos(); }
	auto drumfills() const { return m_core->fills(); }
	auto drumfillIt() const { return drumfills().begin() + static_cast<std::ptrdiff_t>(m_core->fill_index()); }
	float drumfillHits() const { return m_core->state().fill_hits; }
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
	double glow(size_t event) const { return m_core->glow(event); }
	double whammy(size_t event) const { return m_core->whammy(event); }
	AnimValue& hitAnimation(size_t chord, unsigned fret) { return m_animation[chord][fret]; }

  private:
	void notify(rust::Slice<instrument::Notification const> effects);
	Listener& m_listener;
	bool m_drums;
	bool m_proMode;
	rust::Box<instrument::Guitar> m_core;
	std::vector<std::array<AnimValue, 5>> m_animation;
};
