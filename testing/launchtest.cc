#include "common.hh"
#include "performous-core/src/cli.rs.h"
#include "performous-core/src/game.rs.h"

#include <string>
#include <vector>

namespace {
	class TestDesktop final : public desktop::FrameHost {
		std::vector<std::string>& calls;
		rust::Box<desktop::Desktop> state = desktop::desktop();
		unsigned inputIndex = 0;
		unsigned actionIndex = 0;
		unsigned count = 0;
		unsigned frames = 0;
	public:
		explicit TestDesktop(std::vector<std::string>& log): calls(log) {}
		~TestDesktop() override { calls.emplace_back("drop"); }
		void loading(desktop::LoadStep step, float progress) noexcept override {
			calls.emplace_back("step " + std::to_string(static_cast<unsigned>(step)) + " " + std::to_string(int(progress * 100)));
		}
		void load_sample(rust::Str name, rust::Str file) noexcept override {
			if (++count == 1 || count == 12) calls.emplace_back(std::string(name) + " " + std::string(file));
		}
		std::unique_ptr<Screen> make_screen(desktop::ScreenKind kind) noexcept override {
			if (kind == desktop::ScreenKind::Intro) calls.emplace_back("screens " + std::to_string(count));
			calls.emplace_back("create " + std::to_string(static_cast<unsigned>(kind)));
			return {};
		}
		void leave_screen(std::size_t index) noexcept override {
			calls.emplace_back("leave " + std::to_string(index));
			if (index == 0) state->activate("Sing");
		}
		void enter_screen(std::size_t index) noexcept override {
			calls.emplace_back("enter " + std::to_string(index));
			if (index == 0) state->activate("Songs");
		}
		void screenshot() override { calls.emplace_back("capture"); }
		void screenshot_notice(bool saved) noexcept override { calls.emplace_back(saved ? "saved" : "failed"); }
		void ready() noexcept override { calls.emplace_back("ready"); }
		void save() noexcept override { calls.emplace_back("save"); }
		bool finished() const noexcept override { return frames == 2; }
		bool begin_frame() noexcept override { calls.emplace_back("begin"); return false; }
		bool perform(desktop::FrameOp op, std::int64_t) noexcept override {
			if (op == desktop::FrameOp::Draw) calls.emplace_back("draw");
			return true;
		}
		desktop::Desktop& runtime() noexcept override { return *state; }
		desktop::PlatformInput poll_input(bool) override {
			switch (inputIndex++) {
				case 0: return {true, 0x300, 68, 0, 0, {}};
				case 1: return {true, 0x300, 70, 0, 0, {}};
				case 2: return {true, 0x303, 0, 0, 0, {'o', 'k'}};
				default: return {};
			}
		}
		void forward(desktop::ScreenInput const& event) override {
			calls.emplace_back(event.text.begin(), event.text.end());
		}
		void fullscreen() override { calls.emplace_back("fullscreen"); }
		desktop::Navigation next_action() noexcept override {
			desktop::Navigation next{};
			next.present = actionIndex < 2;
			next.action.button = actionIndex++ == 0 ? input::NavButton::VOLUME_DOWN : input::NavButton::START;
			return next;
		}
		void adjust_volume(desktop::Volume volume) override {
			calls.emplace_back(std::string(volume.music ? "music " : "preview ") + std::to_string(volume.direction));
		}
		void navigate(input::Action const& action) override {
			calls.emplace_back(action.button == input::NavButton::START ? "start" : "other");
		}
		void resize() override { calls.emplace_back("resize"); }
		void frame_error(rust::Str message) noexcept override { calls.emplace_back(std::string(message)); }
		void end_frame() noexcept override { ++frames; calls.emplace_back("end"); }
		void log_profile(rust::Str) const noexcept override {}
	};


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
		std::unique_ptr<desktop::FrameHost> open_game(Bytes path) noexcept override {
			calls.emplace_back("game " + std::string(path.begin(), path.end()));
			return std::make_unique<TestDesktop>(calls);
		}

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
	EXPECT_THAT(app.calls, ElementsAre("audio info", "read", "paths/songs", "a", "b", "audio/devices", "line", "game out",
		"step 0 50", "drum bass sounds/drum_bass.ogg", "notice.ogg notice.ogg", "step 1 70", "screens 12",
		"create 0", "create 1", "create 2", "create 3", "create 4", "create 5", "create 6", "create 7",
		"step 2 80", "enter 0", "step 3 100", "ready", "begin", "leave 0", "enter 1", "draw",
		"fullscreen", "ok", "preview -1", "start", "resize", "end",
		"begin", "capture", "saved", "leave 1", "enter 2", "draw", "resize", "end", "save", "drop"));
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
