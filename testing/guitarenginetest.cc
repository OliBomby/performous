#include "common.hh"

#include "game/controllers.hh"
#include "performous-core/src/instrument.rs.h"

#include <initializer_list>
#include <vector>

// The live Rust band session driven by timestamped input events, without graphics, audio or config.

namespace {
	constexpr unsigned kidsLevel = 0, hardLevel = 3, expertLevel = 4;
	const unsigned expert = 0x60;  // Base MIDI pitch of the expert notes, + fret

	/// Correctness and God Mode read this clock, so tests control how animations progress
	Time fakeNow;
	Time fakeClock() { return fakeNow; }

	struct Note { unsigned fret; double begin, end; };

	instrument::Part makeTrack(std::initializer_list<Note> notes) {
		instrument::Part track{rust::String("guitar"), {}};
		for (auto const& n: notes) track.lane_mut(expert + n.fret).notes.push_back({n.begin, n.end});
		return track;
	}

	struct FakeClock {
		FakeClock() { animclock::now = &fakeClock; }
		~FakeClock() { animclock::now = &animclock::realNow; }
	};

	/// Supply deterministic input and collect feedback from the live session.
	class Player final: public instrument::BandSignals {
		FakeClock m_clock;  // Before the engine, whose animations read the clock when constructed
	  public:
		Player(instrument::Part const& track, bool drums = false, unsigned level = expertLevel):
		  session(instrument::band_session(drums, false, false)),
		  device{{}, drums ? input::DevType::DRUMS : input::DevType::GUITAR, input::queue()},
		  tracks(instrument::tracks(device.device)) {
			menu.nav.open = false;
			EXPECT_TRUE(session->select_part(track, level));
		}
		instrument::Guitar const& game() const { return session->game(); }
		/// Run one frame at song time t with the given events (all stamped with t)
		void frame(double t, std::initializer_list<std::pair<input::ButtonId, double>> events = {}) {
			fakeNow += clockDur(Seconds(t - m_last > 0.0 ? t - m_last : 0.0));
			m_last = t;
			instrument::Settings settings{};
			settings.missPenalty = true;
			session->start_frame(t, settings);
			for (auto const& e: events) {
				input::InputEvent ev{};
				ev.device = device.device;
				ev.button = to_underlying(e.first);
				ev.value = e.second;
				device.events->push(ev);
			}
			auto batch = session->events(device, participant, menu, *tracks, *overlay, *this);
			ASSERT_EQ(batch.end, instrument::BatchEnd::Drained);
			session->finish(participant, *overlay, *this);
		}
		void hold(double t, input::ButtonId fret) { frame(t, {{fret, 1.0}}); }
		void release(double t, input::ButtonId fret) { frame(t, {{fret, 0.0}}); }
		void pick(double t) { frame(t, {{input::ButtonId::GUITAR_PICK_DOWN, 1.0}, {input::ButtonId::GUITAR_PICK_DOWN, 0.0}}); }
		void hit(double t, input::ButtonId pad) { frame(t, {{pad, 1.0}}); }

		mutable std::vector<std::string> misses;
		mutable unsigned randomCalls = 0;
		rust::Box<instrument::Overlay> overlay = instrument::overlay();
		instrument::Participation participant = instrument::participate(-1.0);
		rust::Box<instrument::BandSession> session;
	  private:
		bool paused() const noexcept override { return false; }
		double noise() const noexcept override { return 0.; }
		std::uint32_t random_index() const noexcept override { ++randomCalls; return 11; }
		void sample(rust::Str name) const override { misses.emplace_back(std::string(name)); }
		rust::String message(rust::Str key) const override { return rust::String(std::string(key)); }
		void drum_hit(double, std::uint32_t, std::uint32_t) const override {}
		input::Claim device;
		rust::Box<instrument::Tracks> tracks;
		instrument::Panel menu = instrument::panel();
		double m_last = 0.0;
	};

	using B = input::ButtonId;
}

TEST(GuitarEngine, BuildsChordsFromSimultaneousNotes) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 1.0, 1.0}, {2, 2.0, 2.0}});
	Player p(track);
	auto const& chords = p.game().chords();
	ASSERT_EQ(chords.size(), 2u);
	EXPECT_EQ(chords[0].polyphony, 2u);
	EXPECT_TRUE(chords[0].fret[0] && chords[0].fret[1]);
	EXPECT_EQ(chords[1].polyphony, 1u);
	EXPECT_DOUBLE_EQ(p.game().chords().front().begin, 1.0);
}

TEST(GuitarEngine, UnavailableDifficultyIsRejected) {
	auto track = makeTrack({{0, 1.0, 1.0}, {0, 2.0, 2.0}});
	EXPECT_TRUE(track.supports(expertLevel));
	EXPECT_FALSE(track.supports(hardLevel));
}

TEST(GuitarEngine, PickOnTimeScoresFullPoints) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_GREEN);
	p.pick(1.0);
	EXPECT_EQ(p.game().state().streak, 1);
	EXPECT_DOUBLE_EQ(p.game().state().score, 50.0);
	EXPECT_EQ(p.game().chords()[0].status, 2u);  // picked
	EXPECT_TRUE(p.misses.empty());
}

TEST(GuitarEngine, LatePickScoresLess) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_GREEN);
	p.pick(1.08);  // 80 ms late
	EXPECT_DOUBLE_EQ(p.game().state().score, 30.0);
}

TEST(GuitarEngine, ChordScoresPerNote) {
	auto track = makeTrack({{0, 1.0, 1.0}, {2, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.frame(0.9, {{B::GUITAR_GREEN, 1.0}, {B::GUITAR_YELLOW, 1.0}});
	p.pick(1.0);
	EXPECT_DOUBLE_EQ(p.game().state().score, 100.0);
}

TEST(GuitarEngine, PickWithWrongFretIsAMiss) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_RED);
	p.pick(1.0);
	EXPECT_EQ(p.game().state().streak, 0);
	ASSERT_EQ(p.misses.size(), 1u);
	EXPECT_EQ(p.randomCalls, 1u);
	EXPECT_EQ(p.misses[0], "guitar fail6");
	EXPECT_DOUBLE_EQ(p.game().state().score, 0.0);  // The miss penalty never makes the score negative
}

TEST(GuitarEngine, UnplayedChordIsPassedAndBreaksTheStreak) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}, {2, 3.0, 3.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_GREEN);
	p.pick(1.0);
	EXPECT_EQ(p.game().state().streak, 1);
	p.frame(2.0 + 0.15 + 0.01);
	EXPECT_EQ(p.game().state().streak, 0);
	EXPECT_EQ(p.participant.passed, 2u);  // The first chord (played) and the second one (missed)
}

TEST(GuitarEngine, LowerFretsMayBeHeldForSingleNotes) {
	// A single note only requires the frets right of it to match: lower frets may be held too
	auto track = makeTrack({{2, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.frame(0.9, {{B::GUITAR_GREEN, 1.0}, {B::GUITAR_YELLOW, 1.0}});
	p.pick(1.0);
	EXPECT_EQ(p.game().state().streak, 1);
}

TEST(GuitarEngine, HammerOnHitsTappableNote) {
	// Red follows green quickly, so it is tappable
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 1.1, 1.1}, {2, 3.0, 3.0}});
	Player p(track);
	ASSERT_TRUE(p.game().chords()[1].tappable);
	p.hold(0.9, B::GUITAR_GREEN);
	p.pick(1.0);
	p.hold(1.1, B::GUITAR_RED);  // Hammer-on: press without picking
	EXPECT_EQ(p.game().state().streak, 2);
	EXPECT_EQ(p.game().chords()[1].status, 1u);  // tapped
}

TEST(GuitarEngine, PullOffHitsTappableNote) {
	// Red then green: releasing red while holding green plays the green note
	auto track = makeTrack({{1, 1.0, 1.0}, {0, 1.1, 1.1}, {2, 3.0, 3.0}});
	Player p(track);
	ASSERT_TRUE(p.game().chords()[1].tappable);
	p.frame(0.9, {{B::GUITAR_GREEN, 1.0}, {B::GUITAR_RED, 1.0}});
	p.pick(1.0);
	ASSERT_EQ(p.game().state().streak, 1);
	p.release(1.1, B::GUITAR_RED);
	EXPECT_EQ(p.game().state().streak, 2);
	EXPECT_EQ(p.game().chords()[1].status, 1u);
}

TEST(GuitarEngine, NoHammerOnAfterAMiss) {
	// After a miss, correctness drops to the miss volume (0 here), which disables tapping
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 1.1, 1.1}, {2, 3.0, 3.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_YELLOW);
	p.pick(1.0);  // miss
	p.release(1.05, B::GUITAR_YELLOW);
	p.hold(1.1, B::GUITAR_RED);
	EXPECT_EQ(p.game().state().streak, 0);
	EXPECT_EQ(p.game().chords()[1].status, 0u);
}

TEST(GuitarEngine, HoldingASustainScoresOverTime) {
	auto track = makeTrack({{0, 1.0, 3.0}, {1, 4.0, 4.0}});
	Player p(track);
	p.hold(0.9, B::GUITAR_GREEN);
	p.pick(1.0);
	double const afterPick = p.game().state().score;
	for (double t = 1.1; t <= 2.0 + 1e-9; t += 0.1) p.frame(t);
	EXPECT_NEAR(p.game().state().score - afterPick, 50.0, 1e-6);  // 50 points per second held
	p.release(2.0, B::GUITAR_GREEN);
	p.frame(2.5);
	EXPECT_NEAR(p.game().state().score - afterPick, 50.0, 1e-6);  // Nothing more once released
}

TEST(GuitarEngine, HoldingTheLastChordToTheEndIsSafe) {
	// m_chordIt reaches end() while the last sustain is still held (issue #768)
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 4.0}});
	Player p(track);
	p.hold(1.9, B::GUITAR_RED);
	p.pick(2.0);
	for (double t = 2.1; t < 4.5; t += 0.1) p.frame(t);
	EXPECT_NEAR(p.game().state().score, 50.0 + 2.0 * 50.0, 1e-6);
}

TEST(GuitarEngine, UpdateMarksChordsPassed) {
	// Without drawing anything: this rule used to run while drawing the notes
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track);
	p.frame(1.5);
	EXPECT_TRUE(p.game().chords()[0].passed);
	EXPECT_FALSE(p.game().chords()[1].passed);
}

TEST(GuitarEngine, DrumHitOnTime) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 1.0, 1.0}, {2, 2.0, 2.0}});
	Player p(track, true);
	p.hit(1.0, B::DRUMS_KICK);
	EXPECT_EQ(p.game().state().streak, 0);  // Chord not complete yet
	p.hit(1.01, B::DRUMS_RED);
	EXPECT_EQ(p.game().state().streak, 1);
	EXPECT_EQ(p.game().chords()[0].status, 2u);
}

TEST(GuitarEngine, WrongDrumPadIsPenalisedOnce) {
	auto track = makeTrack({{0, 1.0, 1.0}, {1, 2.0, 2.0}});
	Player p(track, true);
	p.hit(1.0, B::DRUMS_KICK);
	ASSERT_DOUBLE_EQ(p.game().state().score, 50.0);
	p.hit(1.5, B::DRUMS_YELLOW);
	ASSERT_EQ(p.misses.size(), 1u);
	EXPECT_EQ(p.randomCalls, 0u);
	EXPECT_EQ(p.misses[0], "drum hi-hat");
	EXPECT_DOUBLE_EQ(p.game().state().score, 0.0);  // One penalty of 50 points
}

TEST(GuitarEngine, KidsModeAcceptsAnyDrumPad) {
	instrument::Part track{rust::String("drums"), {}};
	unsigned const kids = 0x3C;
	track.lane_mut(kids + 1).notes.push_back({1.0, 1.0});
	track.lane_mut(kids + 1).notes.push_back({2.0, 2.0});
	Player p(track, true, kidsLevel);
	p.hit(1.0, B::DRUMS_GREEN);
	EXPECT_EQ(p.game().state().streak, 1);
	EXPECT_TRUE(p.misses.empty());
}

TEST(GuitarEngine, WrongDrumPadOnTimeIsAMiss) {
	// A pad that is not in the chord used to count as a hit the first time (m_notes[nullptr] was 0)
	auto track = makeTrack({{0, 1.0, 1.0}, {0, 2.0, 2.0}, {0, 3.0, 3.0}});
	Player p(track, true);
	p.hit(1.0, B::DRUMS_YELLOW);
	ASSERT_EQ(p.misses.size(), 1u);
	EXPECT_EQ(p.game().state().streak, 0);
	EXPECT_EQ(p.game().chords()[0].status, 0u);
	p.hit(2.0, B::DRUMS_YELLOW);
	EXPECT_EQ(p.misses.size(), 2u);
}

TEST(GuitarEngine, DrumChordCountsEachPadOnce) {
	// The wrong pad used to raise the status of a chord above its polyphony
	auto track = makeTrack({{0, 1.0, 1.0}, {0, 2.0, 2.0}});
	Player p(track, true);
	p.hit(1.0, B::DRUMS_YELLOW);
	p.hit(1.01, B::DRUMS_KICK);
	p.hit(1.02, B::DRUMS_KICK);
	EXPECT_EQ(p.game().chords()[0].status, 1u);
	EXPECT_EQ(p.misses.size(), 2u);  // The wrong pad and the second kick
}

TEST(InstrumentMenu, CommandsPrecedeSelectionAndRefresh) {
	using namespace instrument;
	struct PlayerMenu final: MenuActions {
		std::vector<std::string> log;
		Change change{Choice::Level, 3};
		void saveReport() override { log.emplace_back("report"); }
		void activate(rust::Str name) override { log.emplace_back(std::string(name)); }
		Change adjustment() override { log.emplace_back("adjust"); return change; }
		void finalizeTrackChange() override { log.emplace_back("track"); }
		bool selectLevel(int level) override { log.emplace_back(std::to_string(level)); return false; }
		void rejoin() override { log.emplace_back("rejoin"); }
		void updateJoinMenu() override { log.emplace_back("refresh"); }
	} menu;
	EventBatch batch{};
	batch.end = BatchEnd::Adjust;
	batch.responses[0].effect = PanelEffect::Report;
	batch.responses[1].effect = PanelEffect::Report;
	batch.deliver(menu);
	EXPECT_EQ(menu.log, (std::vector<std::string>{"report", "report", "adjust", "3", "refresh"}));

	menu.log.clear();
	menu.change.choice = Choice::Rejoin;
	batch.responses[0].effect = PanelEffect::Changed;
	batch.responses[1].effect = PanelEffect::Idle;
	batch.deliver(menu);
	EXPECT_EQ(menu.log, (std::vector<std::string>{"adjust", "rejoin", "refresh"}));

	menu.log.clear();
	menu.change.choice = Choice::Keep;
	batch.responses[0].effect = PanelEffect::Restart;
	batch.deliver(menu);
	batch.responses[0].effect = PanelEffect::Quit;
	batch.deliver(menu);
	EXPECT_EQ(menu.log, (std::vector<std::string>{"Sing", "adjust", "refresh", "Songs", "adjust", "refresh"}));
}
