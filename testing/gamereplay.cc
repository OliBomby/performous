#include "gamereplay.hh"

#include "game/animvalue.hh"
#include "game/dancesteps.hh"
#include "performous-core/src/guitar.rs.h"

#include <fmt/format.h>

#include <algorithm>
#include <cmath>
#include <deque>
#include <stdexcept>

namespace {
	Time g_now;
	Time replayClock() { return g_now; }

	struct ClockOverride {
		ClockOverride() { g_now = Time(); animclock::now = &replayClock; }
		~ClockOverride() { animclock::now = &animclock::realNow; }
	};

	void setWall(double wall) { g_now = Time() + std::chrono::duration_cast<Clock::duration>(Seconds(wall)); }

	instrument::Settings settingsOf(nlohmann::json const& s) {
		instrument::Settings out;
		out.missPenalty = s.at("game/instrument_miss_penalty").get<bool>();
		out.missVolumePercent[0] = s.at("audio/miss_volume_kids").get<unsigned>();
		out.missVolumePercent[1] = s.at("audio/miss_volume_easy").get<unsigned>();
		out.missVolumePercent[2] = s.at("audio/miss_volume_medium").get<unsigned>();
		out.missVolumePercent[3] = s.at("audio/miss_volume_hard").get<unsigned>();
		out.missVolumePercent[4] = s.at("audio/miss_volume_expert").get<unsigned>();
		return out;
	}

	instrument::Part trackOf(nlohmann::json const& chart) {
		instrument::Part track{rust::String(chart.at("track").get<std::string>()), {}};
		for (auto const& [pitch, notes]: chart.at("notes").items()) {
			auto& d = track.lane_mut(static_cast<unsigned>(std::stoul(pitch))).notes;
			for (auto const& n: notes) d.push_back({n[0].get<double>(), n[1].get<double>()});
		}
		return track;
	}

	struct State {
		double score = 0.0, starmeter = 0.0;
		int streak = 0, longestStreak = 0;
	};

	charts::Steps danceNotesOf(nlohmann::json const& chart) {
		charts::Steps out{};
		for (auto const& n: chart.at("notes")) {
			out.arrows.push_back({n[2].get<unsigned>(), static_cast<std::uint8_t>(n[3].get<std::string>().at(0)),
				n[0].get<double>(), n[1].get<double>(), 0.0});
		}
		return out;
	}

	/// Replay a dance player through the Rust dance engine: everything must be equal (no animated values or randomness)
	ReplayResult replayDance(nlohmann::json const& report, nlohmann::json const& player) {
		charts::DanceTracks tracks;
		for (auto const& s: report.at("song").at("stops")) tracks.stops.push_back({s[0].get<double>(), s[1].get<double>()});
		auto engine = dance::player(tracks);
		bool const penalty = player.at("settings").at("game/instrument_miss_penalty").get<bool>();

		ReplayResult result;
		State expected;
		bool frameOpen = false;
		double frameTime = 0.0;
		auto compare = [&](State const& want, char const* where, std::size_t index) {
			++result.checks;
			result.maxScoreDiff = std::max(result.maxScoreDiff, std::abs(engine->score().points - want.score) / std::max(1.0, std::abs(want.score)));
			// Scores are sums of whole points: equal, but compared as floating point values
			bool const sameScore = std::abs(engine->score().points - want.score) <= 1e-12 * std::max(1.0, std::abs(want.score));
			if (sameScore && engine->score().streak == want.streak && engine->score().longest == want.longestStreak) return;
			if (result.mismatches++ < 5) {
				result.firstMismatches.push_back(fmt::format(
				  "entry {} ({}) at chart time {:.3f}: score {} vs recorded {}, streak {}/{} vs {}/{}",
				  index, where, frameTime, engine->score().points, want.score, engine->score().streak, engine->score().longest,
				  want.streak, want.longestStreak));
			}
		};
		auto endFrame = [&](std::size_t index, bool stateFollows) {
			if (!frameOpen) return;
			engine->update(frameTime, penalty);
			frameOpen = false;
			if (!stateFollows) compare(expected, "frame", index);
		};
		auto const& entries = player.at("events");
		for (std::size_t i = 0; i < entries.size(); ++i) {
			auto const& e = entries[i];
			std::string const type = e[0].get<std::string>();
			if (type == "f") {
				endFrame(i, false);
				frameTime = engine->begin_frame(e[1].get<double>()).time;
				frameOpen = true;
				++result.frames;
			} else if (type == "i") {
				engine->input(frameTime, e[1].get<unsigned>(), e[2].get<double>() != 0.0, penalty);
			} else if (type == "s") {
				endFrame(i, true);
				expected = {e[1].get<double>(), 0.0, e[2].get<int>(), e[3].get<int>()};
				compare(expected, "state", i);
			} else if (type == "c") {
				engine->set_steps(dance::ordered_steps(danceNotesOf(player.at("charts").at(e[1].get<std::size_t>()))));
			} else if (type == "j") {
				engine->reset_score();
			} else {
				throw std::runtime_error("Unknown entry type " + type);
			}
		}
		endFrame(entries.size(), false);
		result.finalScore = engine->score().points;
		result.longestStreak = engine->score().longest;
		return result;
	}
}

ReplayResult replayPlayer(nlohmann::json const& report, nlohmann::json const& player, double scoreTolerance) {
	if (player.at("instrument").get<std::string>() == "dance") return replayDance(report, player);
	ClockOverride clock;  // Before the engine: its AnimValues read the clock when constructed
	bool const drums = player.at("instrument").get<std::string>() == "drums";
	auto engine = instrument::new_guitar(drums, player.at("proMode").get<bool>(), report.at("song").at("hasBRE").get<bool>());
	auto settings = settingsOf(player.at("settings"));
	std::vector<instrument::Part> tracks;
	for (auto const& c: player.at("charts")) tracks.push_back(trackOf(c));

	ReplayResult result;
	State expected;   // Last state recorded
	bool frameOpen = false;
	double frameTime = 0.0;
	auto compare = [&](State const& want, char const* where, std::size_t index) {
		++result.checks;
		result.maxScoreDiff = std::max(result.maxScoreDiff, std::abs(engine->state().score - want.score) / std::max(1.0, std::abs(want.score)));
		result.maxStarmeterDiff = std::max(result.maxStarmeterDiff, std::abs(engine->state().meter - want.starmeter) / std::max(1.0, std::abs(want.starmeter)));
		auto close = [](double a, double b, double tol) { return std::abs(a - b) <= tol * std::max(1.0, std::abs(b)); };
		bool ok = close(engine->state().score, want.score, scoreTolerance) && close(engine->state().meter, want.starmeter, 1e-12)
		  && engine->state().streak == want.streak && engine->state().longest == want.longestStreak;
		if (ok) return;
		if (result.mismatches++ < 5) {
			result.firstMismatches.push_back(fmt::format(
			  "entry {} ({}) at song time {:.3f}: score {} vs recorded {}, streak {}/{} vs {}/{}, star meter {} vs {}",
			  index, where, frameTime, engine->state().score, want.score, engine->state().streak, engine->state().longest,
			  want.streak, want.longestStreak, engine->state().meter, want.starmeter));
		}
	};
	// A frame ends with the engine's update. Its state is recorded right after when it changed,
	// otherwise it must still be the last one recorded (checked before drawing changes anything).
	auto endFrame = [&](std::size_t index, bool stateFollows) {
		if (!frameOpen) return;
		engine->update(frameTime, settings);
		frameOpen = false;
		if (!stateFollows) compare(expected, "frame", index);
	};

	auto const& entries = player.at("events");
	for (std::size_t i = 0; i < entries.size(); ++i) {
		auto const& e = entries[i];
		std::string const type = e[0].get<std::string>();
		if (type == "f") {
			endFrame(i, false);
			frameTime = e[1].get<double>();
			setWall(e[2].get<double>());
			engine->begin_frame(frameTime);
			frameOpen = true;
			++result.frames;
		} else if (type == "p") {
			engine->set_pressed(e[1].get<unsigned>(), e[2].get<bool>());
		} else if (type == "i") {
			auto button = e[1].get<unsigned>();
			auto value = e[2].get<double>();
			// Recorded whammy = (1 + value + 2 * noise) / 4
			double noise = (4.0 * e[3].get<double>() - 1.0 - value) / 2.0;
			engine->input(frameTime, button, value, noise, settings);
		} else if (type == "s") {
			endFrame(i, true);
			expected = {e[1].get<double>(), e[4].get<double>(), e[2].get<int>(), e[3].get<int>()};
			compare(expected, "state", i);
		} else if (type == "d") {
			endFrame(i, false);
			setWall(e[2].get<double>());
			engine->correctness();  // Drawing reads it (and the screen right after), which moves the animation
		} else if (type == "c") {
			auto const index = e[1].get<std::size_t>();
			auto const& chart = player.at("charts").at(index);
			auto const& lanes = tracks.at(index).frets;
			if (!engine->select({lanes.data(), lanes.size()}, chart.at("level").get<unsigned>()))
				throw std::runtime_error("Recorded difficulty not available in the recorded chart");
		} else if (type == "j") {
			engine->reset_score();
		} else {
			throw std::runtime_error("Unknown entry type " + type);
		}
	}
	endFrame(entries.size(), false);
	result.finalScore = engine->state().score;
	result.longestStreak = engine->state().longest;
	return result;
}
