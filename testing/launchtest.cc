#include "common.hh"
#include "performous-core/src/cli.rs.h"

#include <string>
#include <vector>

namespace {
	class TestWindow final : public cli::TestWindow {
		std::vector<std::string>& calls;
		int next = 0;
	public:
		explicit TestWindow(std::vector<std::string>& log): calls(log) {}
		~TestWindow() override { calls.emplace_back("close"); }
		cli::TestEvent poll() override {
			using K = cli::TestKind;
			switch (next++) {
				case 0: return {K::Joystick, 0, {}, 0, {input::JoyKind::Axis, 12, 1, -32768}};
				case 1: return {K::Key, 4, "A", 0x40, {}};
				case 2: return {K::Idle, 0, {}, 0, {}};
				case 3: return {K::Joystick, 0, {}, 0, {input::JoyKind::Axis, 12, 1, -32768}};
				case 4: return {K::Key, 41, "Escape", 0, {}};
				default:
					calls.emplace_back("overrun");
					return {K::Close, 0, {}, 0, {}};
			}
		}
		void refresh() override { calls.emplace_back("swap"); }
	};


	class TestApplication final : public cli::Application {
		using Bytes = rust::Slice<std::uint8_t const>;
	public:
		std::vector<std::string> calls;
		bool audioAvailable = true;
		void print(bool error, Bytes bytes) noexcept override {
			calls.emplace_back((error ? "error " : "out ") + std::string(bytes.begin(), bytes.end()));
		}
		bool initialize(Bytes level) noexcept override {
			calls.emplace_back("audio " + std::string(level.begin(), level.end()));
			return audioAvailable;
		}
		cli::Features features() const noexcept override { return {true, false, false}; }
		void configure() noexcept override { calls.emplace_back("read"); }
		void audio_help(rust::Str) noexcept override { calls.emplace_back("devices"); }
		void override_list(rust::Str name, rust::Slice<cli::Argument const> values) noexcept override {
			calls.emplace_back(std::string(name));
			for (auto const& arg: values) calls.emplace_back(arg.bytes.begin(), arg.bytes.end());
		}
		std::unique_ptr<cli::TestWindow> joystick_test() override {
			calls.emplace_back("test");
			return std::make_unique<TestWindow>(calls);
		}
		void play(Bytes path) noexcept override { calls.emplace_back("game " + std::string(path.begin(), path.end())); }

		bool run(std::initializer_list<std::string> args) {
			calls.clear();
			rust::Vec<cli::Argument> list;
			for (auto const& arg: args)
				list.push_back(cli::argument({reinterpret_cast<std::uint8_t const*>(arg.data()), arg.size()}));
			return cli::launch(*this, std::move(list), "Game", "v");
		}
	};
}

TEST(Launch, appliesFolderAndDeviceOverridesOnlyAfterConfiguration) {
	TestApplication app;
	ASSERT_TRUE(app.run({"--log", "info", "a", "--audio", "line", "b", "--songlist", "out"}));
	EXPECT_THAT(app.calls, ElementsAre("audio info", "read", "paths/songs", "a", "b", "audio/devices", "line", "game out"));
	ASSERT_TRUE(app.run({"--log", "info", "--jstest", "dir"}));
	EXPECT_THAT(app.calls, ElementsAre("audio info", "read", "paths/songs", "dir", "test",
		"out Joy ID=12, axis=1, value=-32768.\n", "out Keyboard key=4(A), modifier=CTRL.\n", "swap", "close"));
}

TEST(Launch, preservesEarlyReturnOrderAndAudioFailure) {
	TestApplication app;
	ASSERT_TRUE(app.run({"--log", "info", "--audiohelp", "--jstest", "--audio", "line", "dir"}));
	EXPECT_THAT(app.calls, ElementsAre("audio info", "read", "devices"));
	app.audioAvailable = false;
	ASSERT_FALSE(app.run({"--log", "debug"}));
	EXPECT_THAT(app.calls, ElementsAre("audio debug"));
	ASSERT_TRUE(app.run({"--log", "debug", "--version", "--help"}));
	EXPECT_THAT(app.calls, ElementsAre("out Game v\n"));
}
