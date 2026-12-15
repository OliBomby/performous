#include "common.hh"

#include "performous-core/src/dance.rs.h"
#include "game/notes.hh"

#include <initializer_list>
#include <vector>

// The live Rust dance session driven by panel presses at known song times, without graphics, audio or config.

namespace {
	struct Step { unsigned panel; double begin, end; Note::Type type; };

	charts::Steps makeNotes(std::initializer_list<Step> steps) {
		charts::Steps out{};
		for (auto const& s: steps)
			out.arrows.push_back({s.panel, static_cast<std::uint8_t>(s.type), s.begin, s.end, 0.0});
		return out;
	}

	Step tap(unsigned panel, double t) { return {panel, t, t, Note::Type::TAP}; }
	Step hold(unsigned panel, double begin, double end) { return {panel, begin, end, Note::Type::HOLDBEGIN}; }
	Step mine(unsigned panel, double t) { return {panel, t, t, Note::Type::MINE}; }

	struct Player {
		unsigned stops = 0;
		std::vector<int> bigStreaks;
		bool penalty = true;
		instrument::Participation participant = instrument::participate(-1.0);
		rust::Box<dance::Session> session;
		input::Claim device{{}, input::DevType::DANCEPAD, input::queue()};
		rust::Box<instrument::Tracks> tracks = instrument::tracks(device.device);
		instrument::Panel menu = instrument::panel();
		explicit Player(charts::Steps const& notes, rust::Vec<charts::Stop> pauses = {}):
		  session(dance::session({{}, std::move(pauses)})) {
			menu.nav.open = false;
			session->select_steps("dance-single", 0, dance::ordered_steps(notes));
		}
		dance::Dance const& game() const { return session->game(); }
		double frame(double t, std::initializer_list<std::pair<unsigned, bool>> events = {}) {
			auto state = session->start_frame(t, penalty, participant);
			if (state.stopped) ++stops;
			for (auto const& [panel, pressed]: events) {
				input::InputEvent ev{};
				ev.device = device.device;
				ev.button = panel;
				ev.value = pressed ? 1.0 : 0.0;
				device.events->push(ev);
			}
			auto batch = session->events(device, participant, menu, *tracks);
			EXPECT_EQ(batch.end, instrument::BatchEnd::Drained);
			if (int streak = session->end_frame(false, participant)) bigStreaks.push_back(streak);
			return state.time;
		}
		/// Press and release a panel
		void step(double t, unsigned panel) { frame(t, {{panel, true}}); frame(t + 0.01, {{panel, false}}); }
	};
}

TEST(DanceEngine, PointsDependOnTheTimingError) {
	EXPECT_EQ(dance::points(0.0), 50.0);
	EXPECT_EQ(dance::points(0.014), 50.0);
	EXPECT_EQ(dance::points(-0.025), 40.0);
	EXPECT_EQ(dance::points(0.04), 30.0);
	EXPECT_EQ(dance::points(0.05), 20.0);
	EXPECT_EQ(dance::points(0.07), 15.0);
	EXPECT_EQ(dance::points(-0.1), 10.0);
	EXPECT_EQ(dance::points(0.14), 5.0);
}

TEST(DanceEngine, ScoresAHitWhenTheNoteHasPassed) {
	Player p(makeNotes({tap(0, 1.0), tap(1, 2.0)}));
	p.step(1.0, 0);
	EXPECT_EQ(p.game().score().streak, 1);
	EXPECT_EQ(p.game().score().points, 0.0);  // Not yet: the note is still in its window
	p.frame(1.2);
	EXPECT_EQ(p.game().score().points, 50.0);
	EXPECT_EQ(p.participant.passed, 1u);
	EXPECT_DOUBLE_EQ(p.game().factor(), 10000.0 / 100.0);
}

TEST(DanceEngine, PressesOutsideTheWindowOrOnTheWrongPanelDoNotHit) {
	Player p(makeNotes({tap(0, 1.0)}));
	p.step(0.8, 0);   // Too early
	p.step(0.95, 1);  // Wrong panel
	EXPECT_EQ(p.game().score().streak, 0);
	p.step(1.1, 0);   // Late but in the window
	p.frame(1.5);
	EXPECT_EQ(p.game().score().points, 10.0);
	EXPECT_EQ(p.game().score().streak, 1);
}

TEST(DanceEngine, APressInTheFrameInWhichANoteLeavesItsWindowStillHits) {
	Player p(makeNotes({tap(0, 1.0), tap(1, 1.3)}));
	p.frame(0.9);
	// At 1.2 the first note (missed) leaves its window, and the second one is 100 ms ahead
	p.frame(1.2, {{1, true}});
	EXPECT_EQ(p.game().score().streak, 1);
	p.frame(1.5);
	EXPECT_EQ(p.game().score().points, 10.0);
}

TEST(DanceEngine, APressHitsTheClosestNoteInItsWindow) {
	Player p(makeNotes({tap(0, 1.0), tap(0, 1.1)}));
	p.step(1.09, 0);  // 90 ms after the first note, 10 ms before the second one
	p.frame(1.5);
	EXPECT_FALSE(p.game().steps()[0].hit);
	EXPECT_TRUE(p.game().steps()[1].hit);
	EXPECT_EQ(p.game().score().points, 50.0);
}

TEST(DanceEngine, AMissEndsTheStreak) {
	Player p(makeNotes({tap(0, 1.0), tap(1, 1.5), tap(2, 2.0)}));
	p.step(1.0, 0);
	p.step(1.5, 1);
	EXPECT_EQ(p.game().score().streak, 2);
	p.frame(2.5);
	EXPECT_EQ(p.game().score().streak, 0);
	EXPECT_EQ(p.game().score().longest, 2);
	EXPECT_EQ(p.game().score().points, 100.0);
}

TEST(DanceEngine, AHoldScoresWhenHeldToTheEnd) {
	Player p(makeNotes({hold(0, 1.0, 2.0)}));
	p.frame(1.0, {{0, true}});
	p.frame(1.5);
	p.frame(2.0, {{0, false}});
	p.frame(2.3);
	EXPECT_EQ(p.game().score().points, 50.0);
	ASSERT_TRUE(p.game().steps().front().released);
}

TEST(DanceEngine, ReleasingAHoldEarlyScoresNothing) {
	Player p(makeNotes({hold(0, 1.0, 2.0)}));
	p.frame(1.0, {{0, true}});
	p.frame(1.5, {{0, false}});
	EXPECT_EQ(p.game().score().streak, 0);
	p.frame(2.3);
	EXPECT_EQ(p.game().score().points, 0.0);
	EXPECT_EQ(p.game().steps().front().release_time, 1.5);
}

TEST(DanceEngine, AHoldReleasedWithinTheToleranceOfItsEndStillScores) {
	Player p(makeNotes({hold(0, 1.0, 2.0)}));
	p.frame(1.0, {{0, true}});
	p.frame(1.9, {{0, false}});  // 100 ms early: within maxTolerance (150 ms)
	EXPECT_EQ(p.game().score().streak, 1);
	p.frame(2.3);
	EXPECT_EQ(p.game().score().points, 50.0);
}

TEST(DanceEngine, SteppingOnAMineCostsPointsWithTheMissPenalty) {
	Player p(makeNotes({tap(0, 1.0), mine(1, 1.5)}));
	p.step(1.0, 0);
	p.step(1.5, 1);
	EXPECT_EQ(p.game().score().streak, 0);
	p.frame(2.0);
	EXPECT_EQ(p.game().score().points, 0.0);  // 50 for the tap, -50 for the mine
}

TEST(DanceEngine, StandingOnAPanelWhenItsMineComesCostsPoints) {
	Player p(makeNotes({mine(1, 1.5)}));
	p.frame(1.0, {{1, true}});
	p.frame(1.45);
	EXPECT_EQ(p.game().score().points, -50.0);
	p.frame(1.5);
	EXPECT_EQ(p.game().score().points, -50.0);  // Once
}

TEST(DanceEngine, MinesCostNothingWithoutTheMissPenalty) {
	Player p(makeNotes({mine(1, 1.5)}));
	p.penalty = false;
	p.step(1.5, 1);
	p.frame(2.0);
	EXPECT_EQ(p.game().score().points, 0.0);
}

TEST(DanceEngine, TheChartStandsStillDuringAStop) {
	Player p(makeNotes({tap(0, 3.0)}), {{1.0, 2.0}});
	EXPECT_EQ(p.frame(0.5), 0.5);
	EXPECT_EQ(p.frame(1.5), 1.0);
	EXPECT_EQ(p.frame(2.9), 1.0);
	EXPECT_EQ(p.stops, 1u);
	EXPECT_EQ(p.frame(3.5), 1.5);
	EXPECT_EQ(p.frame(5.0), 3.0);  // The note, 2 s late in song time
	p.step(5.0, 0);
	p.frame(6.0);
	EXPECT_EQ(p.game().score().points, 50.0);
}

TEST(DanceEngine, ReportsEveryTenthStreak) {
	charts::Steps notes{};
	for (unsigned i = 0; i < 21; ++i) notes.arrows.push_back(makeNotes({tap(i % 4, 1.0 + 0.5 * i)}).arrows[0]);
	Player p(notes);
	for (unsigned i = 0; i < 21; ++i) p.step(1.0 + 0.5 * i, i % 4);
	EXPECT_EQ(p.bigStreaks, (std::vector<int>{10, 20}));
}

TEST(DanceEngine, ResetScoreForgetsScoreAndStreaks) {
	Player p(makeNotes({tap(0, 1.0), tap(0, 2.0)}));
	p.step(1.0, 0);
	p.frame(1.5);
	p.session->rejoin();
	EXPECT_EQ(p.game().score().points, 0.0);
	EXPECT_EQ(p.game().score().streak, 0);
	EXPECT_EQ(p.game().score().longest, 0);
	p.step(2.0, 0);
	p.frame(2.5);
	EXPECT_EQ(p.game().score().points, 50.0);
}
