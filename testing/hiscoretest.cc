#include "game/configuration.hh"
#include "game/hiscore.hh"
#include "game/players.hh"
#include <gtest/gtest.h>

namespace {
	class ScoreHistory: public testing::Test {
		Config original;
	  protected:
		void SetUp() override {
			original.swap(config);
			config.emplace("game/highscore_minimum", ConfigItem(static_cast<unsigned short>(2000)));
			config.emplace("game/difficulty", ConfigItem(static_cast<unsigned short>(0)));
		}
		void TearDown() override { original.swap(config); }
	};
}

TEST_F(ScoreHistory, StableOrderAndOriginalQueryLimit) {
	Hiscore scores;
	scores.addHiscore(5000, 1, 0, 0, "Vocals");
	scores.addHiscore(6000, 3, 0, 0, "Bass");
	scores.addHiscore(5000, 2, 0, 0, "Vocals");
	scores.addHiscore(9000, 1, 0, 1, "Vocals");
	EXPECT_TRUE(scores.hasHiscore(0));
	EXPECT_FALSE(scores.hasHiscore(1));
	EXPECT_EQ(scores.getHiscore(0), 6000u);
	auto all = scores.getHiscores(0);
	ASSERT_EQ(all.size(), 3u);
	EXPECT_EQ(all[1].playerid, 1u);
	EXPECT_EQ(all[2].playerid, 2u);
	EXPECT_EQ(scores.queryHiscore(1, 0, "Vocals").size(), 1u);
	EXPECT_EQ(scores.queryHiscore({}, {}, "", 0).size(), 3u);
	EXPECT_EQ(scores.queryHiscore({}, {}, "", 1).size(), 0u);
	EXPECT_EQ(scores.queryHiscore({}, 0, "", 3).size(), 2u);
}

TEST_F(ScoreHistory, StoredFieldsSurviveXmlRoundTrip) {
	Hiscore scores;
	scores.addHiscore({3000, 42, 12, 0, "夏 & Rock", std::chrono::seconds(4567)});
	scores.addHiscore({2000, 2, 12, 0, "Vocals", std::chrono::seconds(0)});
	saved::Records records;
	scores.save(records);
	auto decoded = saved::decode(records.xml());
	Hiscore loaded;
	loaded.load(std::move(decoded.scores));
	auto items = loaded.getHiscores(12);
	ASSERT_EQ(items.size(), 2u);
	EXPECT_EQ(items[0].track, "夏 & Rock");
	EXPECT_EQ(items[0].unixtime.count(), 4567);
	EXPECT_EQ(items[0].playerid, 42u);
	EXPECT_EQ(items[1].score, 2000u);
	EXPECT_EQ(items[1].unixtime.count(), 0);
}

TEST_F(ScoreHistory, InvalidEntriesAreRejected) {
	Hiscore scores;
	EXPECT_THROW(scores.addHiscore(10001, 1, 1, 0, "Vocals"), std::logic_error);
	EXPECT_THROW(scores.addHiscore(5000, 1, 1, 0, ""), std::runtime_error);
	scores.addHiscore(1999, 1, 1, 0, "Vocals");
	EXPECT_EQ(scores.size(), 0u);
}

TEST_F(ScoreHistory, BrowserPanelKeepsTrackHeadingsTiesAndTimeColumns) {
	Hiscore scores;
	Players players;
	players.addPlayer("River", "", 4u);
	scores.addHiscore({5000, 4, 12, 0, "Vocals", std::chrono::seconds(4567)});
	scores.addHiscore({5000, 9, 12, 0, "Vocals", std::chrono::seconds(0)});
	scores.addHiscore({2500, 4, 12, 0, "Bass", std::chrono::seconds(0)});
	scores.addHiscore({8000, 4, 12, 1, "Vocals", std::chrono::seconds(0)});
	EXPECT_EQ(scores.panel(12, players, "%%  Date"),
		"Bass:\n      2500\tRiver\n\nVocals:\n      5000\tRiver \t%\t\tDate\n"
		"      5000\tUnknown player ID: 9\n\n");
	EXPECT_TRUE(scores.panel(99, players, "").empty());
}
