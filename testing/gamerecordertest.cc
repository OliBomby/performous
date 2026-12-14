#include "common.hh"

#include "game/assets.hh"
#include "performous-core/src/recording.rs.h"

#include <chrono>
#include <filesystem>
#include <fstream>
#include <nlohmann/json.hpp>

namespace {
	class GameRecorder: public ::testing::Test {
	  protected:
		rust::Box<recording::Recorder> rec = recording::recorder();
		fs::path const dir = fs::temp_directory_path() /
			("performous_recording_" + std::to_string(std::chrono::steady_clock::now().time_since_epoch().count()));
		bool created = false;
		void SetUp() override {
			created = fs::create_directory(dir);
			ASSERT_TRUE(created);
		}
		void TearDown() override {
			if (created) fs::remove_all(dir);
		}
		nlohmann::json save(fs::path const& source = {}, instrument::Band const* band = nullptr) {
			instrument::Band empty;
			for (auto const& selection: rec->charts()) empty.add_header(selection.track);
			recording::Options options{};
			auto name = rec->save_band(assets::bytes(dir.u8string()), assets::bytes(source.u8string()), "test", options,
				band ? *band : empty);
			std::ifstream file(assets::path({name.data(), name.size()}));
			return nlohmann::json::parse(file);
		}
		nlohmann::json events() { return save().at("players").at(0).at("events"); }
	};
}

TEST_F(GameRecorder, RecordsCallsInOrder) {
	rec->chart("Guitar", 4);
	rec->frame(1.5);
	rec->pressed(1, true);
	rec->input(11, 1.0, 0.0);
	rec->state(50.0, 1, 1, 50.0);
	rec->draw(1.52);
	auto const e = events();
	ASSERT_EQ(e.size(), 6u);
	EXPECT_EQ(e[0], nlohmann::json({"c", 0}));
	EXPECT_EQ(e[1][0], "f");
	EXPECT_DOUBLE_EQ(e[1][1].get<double>(), 1.5);
	EXPECT_EQ(e[2], nlohmann::json({"p", 1, true}));
	EXPECT_EQ(e[3], nlohmann::json({"i", 11, 1.0, 0.0}));
	EXPECT_EQ(e[4], nlohmann::json({"s", 50.0, 1, 1, 50.0}));
	EXPECT_EQ(e[5][0], "d");
	EXPECT_DOUBLE_EQ(e[5][1].get<double>(), 1.52);
	EXPECT_GE(e[5][2].get<double>(), e[1][2].get<double>());  // Wall-clock time never goes back
}

TEST_F(GameRecorder, StateIsOnlyRecordedWhenItChanges) {
	rec->state(0.0, 0, 0, 0.0);  // Same as the initial state
	rec->state(30.0, 1, 1, 30.0);
	rec->state(30.0, 1, 1, 30.0);
	EXPECT_EQ(events().size(), 1u);
}

TEST_F(GameRecorder, ChartsAreListedOnce) {
	rec->chart("Guitar", 4);
	rec->chart("Bass", 3);
	rec->chart("Guitar", 4);
	ASSERT_EQ(rec->charts().size(), 2u);
	EXPECT_EQ(events()[2], nlohmann::json({"c", 0}));
}

TEST_F(GameRecorder, ChartContainsOnlyTheNotesTheRulesRead) {
	rec->chart("Guitar", 4);
	auto source = instrument::cached_band(false, false, true);
	for (auto pitch: {96u, 84u, 103u}) {
		auto& lane = source.parts[0].lane_mut(pitch);
		lane.notes.push_back(pitch == 103 ? instrument::Span{0.0, 10.0} : instrument::Span{1.0, 1.5});
	}
	auto const chart = save({}, &source)["players"][0]["charts"][0]["notes"];
	EXPECT_EQ(chart, nlohmann::json::parse(R"({"96": [[1.0, 1.5]], "103": [[0.0, 10.0]]})"));
}

TEST_F(GameRecorder, FingerprintIdentifiesContentNotName) {
	auto const a = dir / "performous_fingerprint_a.txt", b = dir / "performous_fingerprint_b.txt";
	std::ofstream(a) << "a";
	std::ofstream(b) << "a";
	auto const first = save(a);
	EXPECT_EQ(first["song"]["fingerprint"], "fnv1a64:af63dc4c8601ec8c");
	EXPECT_EQ(first["song"], save(b)["song"]);
	EXPECT_EQ(first.dump().find("performous_fingerprint"), std::string::npos);
	EXPECT_TRUE(fs::exists(dir / "reports" / "performous-report-2.json"));
}
