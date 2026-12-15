#include "common.hh"
#include "performous-core/src/display.rs.h"
#include "performous-core/src/cli.rs.h"
#include "performous-core/src/cli/desktop.rs.h"
#include "performous-core/src/game.rs.h"

#include "performous-core/src/playback.rs.h"
#include "performous-core/src/sing.rs.h"
#include "performous-core/src/playlist.rs.h"
#include "performous-core/src/menu.rs.h"
#include "performous-core/src/devices.rs.h"
#include <string>
#include <utility>
#include <vector>

namespace {
	class TestDesktop final : public desktop::FrameHost {
		std::vector<std::string>& calls;
		rust::Box<desktop::Desktop> state = desktop::desktop();
		unsigned inputIndex = 0;
		rust::Box<input::Router> controls = input::empty_router();
		unsigned count = 0;
		unsigned frames = 0;
		rust::Box<library::Progress> progress = library::progress();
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
		library::Progress const& library_progress() const noexcept override { return *progress; }
		void loaded(std::size_t) noexcept override { ADD_FAILURE() << "Unexpected library notification"; }
		bool begin_frame() noexcept override { ++frames; calls.emplace_back("begin"); return false; }
		bool perform(desktop::FrameOp op, std::int64_t) noexcept override {
			if (op == desktop::FrameOp::Draw) calls.emplace_back("draw");
			if (op == desktop::FrameOp::Upload) calls.emplace_back("upload");
			if (op == desktop::FrameOp::Prepare) calls.emplace_back("prepare");
			return true;
		}
		desktop::Desktop& runtime() noexcept override { return *state; }
		desktop::PlatformInput poll_input(bool) override {
			switch (inputIndex++) {
				case 0: return {true, 0x300, 68, 0, 0x40, {}, 123};
				case 1: return {true, 0x301, 68, 0, 0x40, {}, 123};
				case 2: return {true, 0x300, 70, 0, 0x40, {}, 123};
				case 3: return {true, 0x301, 70, 0, 0x40, {}, 123};
				case 4: return {true, 0x303, 0, 0, 0, {'o', 'k'}, 123};
				case 5: return {true, 0x300, 81, 0x40, 0x40, {}, 123};
				case 6: return {true, 0x301, 81, 0, 0x40, {}, 123};
				case 7: return {true, 0x300, 40, 0, 0x40, {}, 123};
				default: return {};
			}
		}
		void forward(desktop::ScreenInput const& event) override {
			if (event.typed) calls.emplace_back(event.text.begin(), event.text.end());
		}
		void fullscreen() override { calls.emplace_back("fullscreen"); }
		input::Router& router() noexcept override { return *controls; }
		input::Modes keyboard_modes() const override { return {}; }
		void adjust_volume(desktop::Volume volume) override {
			calls.emplace_back(std::string(volume.music ? "music " : "preview ") + std::to_string(volume.direction));
		}
		void navigate(input::Action const& action) override {
			EXPECT_EQ(action.time, 123);
			calls.emplace_back(action.button == input::NavButton::START ? "start" : "other");
		}
		void resize() override { calls.emplace_back("resize"); }
		void frame_error(rust::Str message) noexcept override { calls.emplace_back(std::string(message)); }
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

// The test executable supplies its own process entry and application.
// No SDL, audio or graphics device is needed for startup diagnostics.
std::unique_ptr<cli::Application> cli::start_desktop(cli::Build& build) noexcept {
	build.package = "Game";
	build.version = "test";
	return std::make_unique<TestApplication>();
}

TEST(Launch, DesktopVersionUsesTheHostBuildBeforeOpeningAnyDevices) {
	cli::Build build{};
	auto app = cli::start_desktop(build);
	rust::Vec<cli::Argument> args;
	std::string flag("--version");
	args.push_back(cli::argument({reinterpret_cast<std::uint8_t const*>(flag.data()), flag.size()}));
	ASSERT_TRUE(cli::launch(*app, std::move(args), build.package, build.version));
	EXPECT_EQ(dynamic_cast<TestApplication&>(*app).calls, std::vector<std::string>{"out Game test\n"});
}

TEST(Launch, appliesFolderAndDeviceOverridesOnlyAfterConfiguration) {
	TestApplication app;
	ASSERT_TRUE(app.run({"--log", "info", "a", "--audio", "line", "b", "--songlist", "out"}));
	EXPECT_THAT(app.calls, ElementsAre("audio info", "read", "paths/songs", "a", "b", "audio/devices", "line", "game out",
		"step 0 50", "drum bass sounds/drum_bass.ogg", "notice.ogg notice.ogg", "step 1 70", "screens 12",
		"create 0", "create 1", "create 2", "create 3", "create 4", "create 5", "create 6", "create 7",
		"step 2 80", "enter 0", "step 3 100", "ready", "begin", "leave 0", "enter 1", "draw", "upload", "prepare",
		"fullscreen", "ok", "preview -1", "start", "resize",
		"begin", "capture", "saved", "leave 1", "enter 2", "draw", "upload", "prepare", "resize", "save", "drop"));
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

namespace {
	struct TestSongHost final : sing::StageHost {
		rust::Box<sing::Stage> stage = sing::stage();
		rust::Box<playback::Output> sound = playback::output();
		library::Chart song = library::empty_chart(0);
		mutable std::vector<std::string> events;
		bool broken = true;
		bool videoEnabled = true;

		sing::Stage const& state() const noexcept override { return *stage; }
		void prepare_video(double) override { events.emplace_back("prepare"); }
		double video_delay() const override { return 0.1; }
		sing::Layers begin_background() override { return {true, 2.4f, true, true, 0.5625f}; }
		void fill_background(textures::Quad const&) override { events.emplace_back("fill"); }
		void draw_background() override { events.emplace_back("background"); }
		void draw_camera() override { events.emplace_back("webcam"); }
		float draw_video(double) override { events.emplace_back("movie"); return 2.0f; }
		void finish_background(float offset) override {
			EXPECT_FLOAT_EQ(offset, 0.45f);
			events.emplace_back("border");
		}
		void update_scores() override { events.emplace_back("scoring"); }
		std::uint32_t karaoke_mode() const override { return 2; }
		bool progressive() const override { return true; }
		bool microphones() const override { return true; }
		void draw_singers(sing::VocalScene scene) override {
			EXPECT_TRUE(scene.paused);
			EXPECT_EQ(scene.karaoke, 2u);
			EXPECT_TRUE(scene.progressive);
			events.emplace_back("singers");
		}
		void draw_timer(sing::Hud const& hud) override {
			EXPECT_FALSE(hud.scene.playback.paused);
			EXPECT_TRUE(hud.scene.playback.playing);
			EXPECT_TRUE(hud.scene.microphones);
			events.emplace_back("timer");
		}
		sing::Stage& runtime() noexcept override { return *stage; }
		library::Chart const& chart() const noexcept override { return song; }
		playback::Output const& output() const noexcept override { return *sound; }
		void progress(rust::Str name, float fraction) override {
			EXPECT_EQ(stage->ready(), fraction == 1.0f);
			events.emplace_back(std::string(name) + std::to_string(int(fraction * 100)));
		}
		bool option(rust::Str key) const override {
			if (key == "graphic/video") return videoEnabled;
			return key == "graphic/webcam";
		}
		bool camera() override {
			events.emplace_back("camera");
			throw std::runtime_error("camera unavailable");
		}
		void video() override { events.emplace_back("video"); }
		void graphics() override { events.emplace_back("graphics"); }
		void notes() override {
			events.emplace_back("notes");
			if (broken) {
				song.warnings = "track";
				throw std::runtime_error("bad notes");
			}
			song.warnings = "";
			song.dance = charts::cached_dance();
			song.music.stems.push_back({"Guitar", {}});
		}
		void activate(rust::Str name) override { events.emplace_back(name); }
		void warning(rust::Str message) override { events.emplace_back(message); }
		rust::String label(rust::Str name) const override {
			events.emplace_back(name);
			return rust::String(std::string(name));
		}
		void voices() override {
			EXPECT_TRUE(sound->paused());
			EXPECT_FALSE(stage->ready());
			events.emplace_back("voices");
		}
		void hide_logo() override { events.emplace_back("hide"); }
		bool results() const noexcept override { return false; }
		bool highscore = false;
		bool karaokeMode = false;
		void help(float) override { events.emplace_back("help"); }
		bool resumeDuringMix = false;
		void mix(bool mute) override {
			if (resumeDuringMix) sound->pause(false);
			events.emplace_back(mute ? "mute" : "mix");
		}
		rust::Box<input::Router> devices = input::empty_router();
		input::Router& router() noexcept override { events.emplace_back("join"); return *devices; }
		void join_hint(rust::Str message) override { events.emplace_back(message); }
		void add_dancer(input::Claim) override { events.emplace_back("dance"); }
		void add_instrument(input::Claim) override { events.emplace_back("instrument"); }
		void grade() override { events.emplace_back("grade"); }
		bool empty = false;
		std::uint32_t results_timeout() const override { events.emplace_back("timeout"); return 5; }
		bool empty_results() const override { return empty; }
		void draw_results() override { events.emplace_back("results"); }
		void draw_instrument_menus() override { events.emplace_back("instruments"); }
		void draw_stage_menu() override { events.emplace_back("menu"); }
		void draw_title() override { events.emplace_back("title"); }
		void setup_vocals() override { events.emplace_back("vocals"); }
		void mark_broken() override { events.emplace_back("broken"); }
		bool post_scores() override { events.emplace_back("scores"); return highscore; }
		bool karaoke() const override { return karaokeMode; }
		void player_song() override { events.emplace_back("player song"); }
		void apply(settings::Edit const& edit) override { events.push_back("apply " + std::string(edit.name)); }
		void flash(rust::Str name) override { events.push_back("flash " + std::string(name)); }
		void pause_camera(bool) override { events.emplace_back("pause camera"); }
		void leave() override { events.emplace_back("leave"); stage->reset(); }
		void reload_chart() override { events.emplace_back("reload"); }
		void reenter() override { events.emplace_back("reenter"); }
		void reset_lyrics() override { events.emplace_back("lyrics"); }
	};
}

TEST(Launch, StageAbortsWithWarningThenLoadsNewInstrumentChartWithoutCamera) {
	TestSongHost host;
	host.song.video.bytes.push_back('v');
	sing::LoadText labels{"C", "V", "N", "M", "F", "broken", "Instrumental"};
	sing::enter(host, labels);
	EXPECT_FALSE(host.stage->ready());
	EXPECT_EQ(host.events, (std::vector<std::string>{"C10", "camera", "V20", "video", "graphics", "N40", "notes", "Songs", "broken\n\ntrack"}));

	host.events.clear();
	host.broken = false;
	host.videoEnabled = false;
	sing::enter(host, labels);
	EXPECT_TRUE(host.stage->ready());
	EXPECT_EQ(host.events, (std::vector<std::string>{"C10", "camera", "V20", "graphics", "N40", "notes", "Guitar", "M70", "voices", "hide", "F100"}));
}

TEST(Launch, StageShortcutsWaitForEntryAndKeepEditsBeforeFlashAndRestart) {
	TestSongHost host;
	desktop::ScreenInput event{};
	event.pressed = event.modified = true;
	event.code = 14;
	sing::stage_input(host, event);
	EXPECT_TRUE(host.events.empty());

	host.broken = false;
	sing::enter(host, {"C", "V", "N", "M", "F", "broken", "Instrumental"});
	host.stage->set_menu(false);
	host.events.clear();
	sing::stage_input(host, event);
	event.code = 4;
	sing::stage_input(host, event);  // Camera fails. Do not edit the preference.
	event.code = 74;
	sing::stage_input(host, event);  // Dance charts ignore Home.
	host.song.dance.tracks.clear();
	sing::stage_input(host, event);
	event.code = 21;
	sing::stage_input(host, event);
	sing::stage_input(host, event);  // The fake reentry leaves the stage unready.
	EXPECT_EQ(host.events, (std::vector<std::string>{"apply game/karaoke_mode", "flash game/karaoke_mode",
		"camera", "lyrics", "leave", "reload", "reenter"}));
}

TEST(Launch, StageResultsPreservePendingPlaylistAndPlayerSelectionOrder) {
	TestSongHost host;
	input::Action event{};
	event.button = input::NavButton::START;
	sing::Playback state{};
	state.results = state.playing = true;
	sing::stage_action(host, state, event, 5);  // Fade on the first press.
	EXPECT_TRUE(host.events.empty());
	sing::stage_action(host, state, event, 5);
	EXPECT_EQ(host.events, (std::vector<std::string>{"scores", "Playlist", "player song", "Players"}));

	host.events.clear();
	host.highscore = true;
	host.karaokeMode = true;
	sing::stage_action(host, state, event, 5);
	EXPECT_EQ(host.events, (std::vector<std::string>{"scores", "Playlist"}));
}

TEST(Launch, StageJoinAndPauseReadTheOriginalButtonAndPlaybackState) {
	TestSongHost host;
	host.song.dance = charts::cached_dance();
	input::Action event{};
	event.button = input::NavButton::START;
	event.device = input::DevType::DANCEPAD;
	sing::Playback state{};
	state.time = 8.0;
	sing::stage_action(host, state, event, 5);
	event.repeat = 1;
	sing::stage_action(host, state, event, 5);
	EXPECT_EQ(host.events, (std::vector<std::string>{"join"}));
	event.device = input::DevType::GENERIC;
	event.button = input::NavButton::PAUSE;
	event.repeat = 0;
	host.sound->pause(false);
	sing::stage_action(host, state, event, 5);
	EXPECT_TRUE(host.sound->paused());
	EXPECT_TRUE(host.stage->menu_open());
}

TEST(Launch, StageFinishesResultsBeforeMenusAndLeavesBeforeDrawingOverlays) {
	TestSongHost host;
	sing::Scene scene{};
	host.stage->set_menu(true);
	auto draw = [&]() {
		host.events.clear();
		sing::finish_stage(host, host.stage->hud(host.song, scene));
	};

	draw();
	EXPECT_THAT(host.events, ElementsAre("timeout", "grade", "instruments", "menu", "title"));

	scene.playback.results = true;
	scene.playback.playing = true;
	draw();
	EXPECT_THAT(host.events, ElementsAre("results", "instruments", "menu", "title"));

	host.empty = true;
	host.stage->set_menu(false);
	draw();
	EXPECT_THAT(host.events, ElementsAre("instruments", "title"));

	scene.playback.playing = false;
	draw();
	EXPECT_THAT(host.events, ElementsAre("scores", "Playlist", "player song", "Players"));

	scene.playback.results = false;
	scene.karaoke = true;
	draw();
	EXPECT_THAT(host.events, ElementsAre("Playlist"));
}

TEST(Launch, StageDrawsLayersInOrderAndSamplesPauseOnBothSidesOfMixing) {
	TestSongHost host;
	sing::prepare_stage(host);
	sing::render_stage(host);
	EXPECT_TRUE(host.events.empty());

	host.broken = false;
	sing::enter(host, {"C", "V", "N", "M", "F", "broken", "Instrumental"});
	host.stage->set_menu(false);
	host.sound->pause(true);
	host.resumeDuringMix = true;
	host.events.clear();
	sing::prepare_stage(host);
	sing::render_stage(host);
	EXPECT_THAT(host.events, ElementsAre("join", "prepare", "fill", "background", "webcam",
		"movie", "border", "mix", "scoring", "singers", "timer", "instruments", "title"));
}

TEST(Launch, StageShowsBandHelpBeforeMixingOnlyForChartsWithControllers) {
	TestSongHost host;
	sing::play_stage(host, -1.0);
	host.song.dance = charts::cached_dance();
	sing::play_stage(host, -1.0);
	sing::play_stage(host, -0.5);
	EXPECT_THAT(host.events, ElementsAre("mix", "help", "mix", "mix"));
}

TEST(Launch, RendersOnceForEachStereoModeAndCompositesLeftBeforeRight) {
	struct Target final: display::RenderTarget {
		std::vector<std::string> steps;
		void notice(rust::Str) override { steps.emplace_back("warn"); }
		void setup(bool stereo) override { steps.emplace_back(stereo ? "stereo" : "mono"); }
		void direct(bool split) override { steps.emplace_back(split ? "split" : "direct"); }
		void render_buffer() override { steps.emplace_back("buffer"); }
		display::Extent composite() override {
			steps.emplace_back("composite");
			return {800, 1200};
		}
		void draw_eye(display::Eye const& eye) override { steps.emplace_back(eye.additive ? "right" : "left"); }
	} target;
	display::render(target, false, false, 0, false);
	display::render(target, true, false, 0, false);
	display::render(target, true, false, 0, false);
	display::render(target, true, true, 2, true);
	display::render(target, true, true, 1, false);
	EXPECT_THAT(target.steps, ElementsAre("mono", "direct", "warn", "mono", "direct", "mono", "direct",
		"stereo", "split", "stereo", "buffer", "composite", "left", "right"));
}

TEST(Launch, OverlayDrawsLabelsInOrderAndUsesTheirWidthOnTheFollowingFrame) {
	struct Panel final: menus::OverlayPainter {
		float line_height() const override { return 0.1f; }
		float width = 0.f;
		std::vector<std::string> calls;
		void backdrop(float w, float height) override {
			width = w;
			EXPECT_FLOAT_EQ(height, 0.255f);
			calls.emplace_back("backdrop");
		}
		float label(Text text, bool selected, float x, float y) override {
			EXPECT_FLOAT_EQ(x, 0.085f - width * 0.5f);
			EXPECT_NEAR(y, calls.size() == 1 ? -0.0425f : 0.0425f, 0.000001f);
			calls.push_back((selected ? "*" : "") + std::string(text.begin(), text.end()));
			return selected ? 0.35f : 0.1f;
		}
		void icon(std::array<float, 4>, float, float, float) override { FAIL() << "Unexpected player icon"; }
		void hint(Text text, float bottom) override {
			EXPECT_FLOAT_EQ(bottom, -0.12f);
			calls.emplace_back(text.begin(), text.end());
		}
	} panel;
	menus::Caption rows[] = {{"One", "First"}, {"Deux", "Sélection"}};
	auto width = menus::paint_captions(panel, 0.f, {rows, 2}, 1);
	EXPECT_FLOAT_EQ(panel.width, 0.f);
	EXPECT_FLOAT_EQ(width, 0.52f);
	EXPECT_THAT(panel.calls, ElementsAre("backdrop", "One", "*Deux", "Sélection"));
	panel.calls.clear();
	rust::String titles[] = {"One", "Deux"};
	menus::paint_titles(panel, width, {titles, 2}, 0);
	EXPECT_FLOAT_EQ(panel.width, width);
	EXPECT_THAT(panel.calls, ElementsAre("backdrop", "*One", "Deux"));
}

TEST(Launch, PlaylistDrawsOldTitlesBeforeRefreshingCoversAndStopsForAnEmptyLibrary) {
	struct Viewer final : playlist::ScreenHost {
		std::vector<std::string> log;
		std::size_t count = 2;
		bool changed = false;
		bool automatic = false;
		void progress(rust::Str message, float value) override {
			log.emplace_back(std::string(message));
			EXPECT_FLOAT_EQ(value, log.back() == "Initializing webcam..." ? 0.1f : 0.2f);
		}
		bool camera() override { log.emplace_back("open"); throw std::runtime_error("camera unavailable"); }
		bool autoplay() const override { return automatic; }
		bool empty() const override { return count == 0; }
		void graphics() override { log.emplace_back("load"); }
		void release_theme() noexcept override { log.emplace_back("theme"); }
		void release_sources() noexcept override { log.emplace_back("sources"); }
		std::size_t snapshot() override { log.emplace_back("snapshot"); return count; }
		playlist::TrackInfo track(std::size_t index) override {
			return {"artist", index ? "second" : "first", 3.75};
		}
		std::uint32_t timeout() const override { return automatic ? 0 : 5; }
		rust::String translate(rust::Str key) const override { return rust::String(std::string(key)); }
		void toggle_pause() override { log.emplace_back("pause"); }
		void shuffle() override { log.emplace_back("shuffle"); }
		bool has_stage() const override { return true; }
		std::shared_ptr<Song> take_next() override { log.emplace_back("next"); return {}; }
		std::size_t reset_filter() override { log.emplace_back("clear"); return 0; }
		std::uint32_t random_index() const noexcept override { return 0; }
		std::shared_ptr<Song> pick(std::size_t) const override { return {}; }
		void set_song(std::shared_ptr<Song>) override { log.emplace_back("song"); }
		void activate(rust::Str name) override { log.emplace_back(std::string(name)); }
		void background() override { log.emplace_back("background"); }
		void webcam() override { log.emplace_back("camera"); }
		void title(rust::Slice<std::uint8_t const> text, float, menus::Row const&) override {
			auto name = std::string(text.begin(), text.end());
			log.emplace_back(name.substr(0, name.find("  ")));
		}
		void popup(rust::Slice<menus::Caption const>, std::uint32_t) override { log.emplace_back("popup"); }
		bool edited() noexcept override { return std::exchange(changed, false); }
		void cover(std::size_t index, display::Matrix const&) override { log.emplace_back(std::to_string(index)); }
	} host;
	auto viewer = playlist::list();
	viewer->start(host);
	EXPECT_THAT(host.log, ElementsAre("Initializing webcam...", "open", "pause",
		"Loading song timestamps...", "snapshot", "load"));
	host.log.clear();
	host.count = 3;
	host.changed = true;
	viewer->draw(host);
	EXPECT_THAT(host.log, ElementsAre("background", "camera", "#1: artist - first +00:00:00",
		"#2: artist - second +00:00:08", "View more options", "snapshot", "snapshot", "2", "1", "0"));

	host.log.clear();
	viewer->leave(host);
	EXPECT_THAT(host.log, ElementsAre("theme", "pause", "sources"));
	host.log.clear();
	host.count = 0;
	viewer->start(host);
	EXPECT_THAT(host.log, ElementsAre("Initializing webcam...", "open", "pause", "Songs",
		"Loading song timestamps...", "snapshot", "load"));
	viewer->leave(host);
	host.log.clear();
	host.automatic = true;
	viewer->start(host);
	EXPECT_THAT(host.log, ElementsAre("Initializing webcam...", "open", "pause",
		"Loading song timestamps...", "snapshot", "load"));
	host.log.clear();
	viewer->draw(host);
	EXPECT_THAT(host.log, ElementsAre("background", "next", "clear", "Songs"));
}

TEST(Launch, IntroUsesPreviousTitleWidthsAndDimsUnavailableSettings) {
	struct Painter final : menus::IntroPainter {
		float width = -1.0f;
		bool rowActive = false;
		unsigned pictures = 0, hints = 0, highlights = 0, values = 0;
		void background(display::Matrix const&) override {}
		void artwork(std::size_t) override { ++pictures; }
		void comment(rust::Str text) override {
			if (pictures == 2 && hints == 1) EXPECT_EQ(std::string(text), "Audio output");
		}
		void help() override { ++hints; }
		void size_highlight(float w, float h) override {
			width = w;
			EXPECT_FLOAT_EQ(h, 0.038f);
		}
		rust::Vec<std::uint8_t> formatted(settings::Item const& item) const override {
			EXPECT_EQ(std::string(item.name), "game/language");
			rust::Vec<std::uint8_t> text;
			text.push_back('A');
			return text;
		}
		void begin_row(float) override {
			EXPECT_FALSE(rowActive);
			rowActive = true;
		}
		void highlight(float, float) override {
			EXPECT_TRUE(rowActive);
			++highlights;
		}
		float option(rust::Slice<std::uint8_t const> title, menus::Row const& row, float, float opacity) override {
			EXPECT_TRUE(rowActive);
			bool disabled = hints == 2 && row.index == 0;
			if (hints == 2) EXPECT_EQ(std::string(title.begin(), title.end()), disabled ? "Backend" : "A");
			EXPECT_FLOAT_EQ(opacity, disabled ? 0.5f : 1.0f);
			return row.selected ? 0.1f : 0.3f;
		}
		void value(settings::Item const& item, float x, float) override {
			EXPECT_TRUE(rowActive);
			EXPECT_EQ(std::string(item.name), "audio/backend");
			EXPECT_FLOAT_EQ(x, -0.32f);
			++values;
		}
		void end_row() noexcept override { rowActive = false; }
	} painter;
	auto intro = menus::intro();
	settings::Menu section{};
	section.items.push_back(rust::String("audio/backend"));
	section.items.push_back(rust::String("game/language"));
	auto registry = settings::registry();
	auto backend = registry->setting("audio/backend");
	*backend = settings::blank_item("option_list");
	backend->name = "audio/backend";
	backend->short_desc = "Backend";
	backend->long_desc = "Audio output";
	registry->setting("game/language")->name = "game/language";
	intro->bind({}, {&section, 1}, *registry);
	intro->paint(painter, 0);
	EXPECT_FLOAT_EQ(painter.width, 0.0f);
	intro->handle(input::NavButton::DOWN);
	intro->handle(input::NavButton::DOWN);
	intro->handle(input::NavButton::START);
	intro->paint(painter, 16);
	EXPECT_FLOAT_EQ(painter.width, 0.36f);
	intro->handle(input::NavButton::START);
	intro->paint(painter, 32);
	EXPECT_FLOAT_EQ(painter.width, 0.16f);
	EXPECT_EQ(painter.pictures, 2u);
	EXPECT_EQ(painter.hints, 2u);
	EXPECT_EQ(painter.highlights, 3u);
	EXPECT_EQ(painter.values, 1u);
	EXPECT_FALSE(painter.rowActive);
}

TEST(Launch, AudioDeviceSaveVerifiesReopenedRoutesAndResetKeepsSystemValues) {
	struct Panel final : devices::Panel {
		settings::Control config{};
		mutable std::string calls;
		std::vector<devices::Route> opened;
		void notice(devices::Notice message) override {
			EXPECT_EQ(message, devices::Notice::Failed);
			calls += "failed ";
		}
		void intro() override { calls += "intro "; }
		void pause() override { calls += "pause "; }
		bool defaults() const override { return true; }
		settings::Control& preferences() override { return config; }
		void reset(bool system) override {
			EXPECT_TRUE(system);
			config.text.clear();
			settings::Field field{};
			field.bytes.push_back(65);
			config.text.push_back(std::move(field));
			calls += "reset ";
		}
		void write() override { calls += "write "; }
		void restart() override { calls += "restart "; }
		void music() override { calls += "music "; }
		rust::Slice<devices::Route const> routes() const override {
			calls += "routes ";
			return {opened.data(), opened.size()};
		}
		void background() override {}
		devices::Areas areas() const override {
			return {textures::layout(1), textures::layout(1), textures::layout(1), textures::layout(1)};
		}
		void size_icons(textures::Layout const&, textures::Layout const&) override {}
		void row(devices::Row const&, float, textures::Layout const&) override {}
		void icon(bool, vocals::StarColor, textures::Layout const&) override {}
		void selector(textures::Layout const&) override {}
		void help() override {}
	} panel;
	rust::Vec<devices::Device> devices;
	devices.push_back({1, 17, rust::String("USB"), rust::String("USB"), 2, 2});
	auto view = devices::assignment(std::move(devices), {});
	panel.opened.push_back({17, rust::String("OUT")});
	view->enter(panel);
	panel.opened.clear();
	panel.calls.clear();
	view->dispatch(panel, input::NavButton::START);
	EXPECT_EQ(panel.calls, "write restart music routes failed ");
	ASSERT_EQ(panel.config.text.size(), 1u);
	auto const& line = panel.config.text[0].bytes;
	EXPECT_EQ(std::string(line.begin(), line.end()), "dev=\"USB\" out=2");
	panel.calls.clear();
	panel.opened.push_back({17, rust::String("OUT")});
	desktop::ScreenInput key{};
	key.pressed = key.modified = key.alt = true;
	key.code = 21;
	view->key(panel, key);
	EXPECT_EQ(panel.calls, "reset write restart music routes ");
	ASSERT_EQ(panel.config.text.size(), 1u);
	EXPECT_EQ(panel.config.text[0].bytes.size(), 1u);
	panel.calls.clear();
	view->dispatch(panel, input::NavButton::START);
	EXPECT_EQ(panel.calls, "write restart music routes intro ");
}

TEST(Launch, SettingsRestoreStereoOnShaderFailureAndPassSystemShortcuts) {
	struct Preferences final : menus::Preferences {
		settings::Item live = settings::blank_item("bool");
		std::string calls;
		settings::Item& item(rust::Str binding) override {
			EXPECT_EQ(std::string(binding), "graphic/stereo3d");
			return live;
		}
		rust::String display(rust::Str) const override { return "Disabled"; }
		void language(rust::Str) override { calls += "language "; }
		void reset_shaders() override {
			EXPECT_TRUE(live.value.current.flag);
			calls += "shaders ";
			throw std::runtime_error("shader failed");
		}
		void save(bool system) override { calls += system ? "save-system " : "save "; }
		void reset_paths(bool system) override { calls += system ? "reset-system " : "reset "; }
		void pause() override { calls += "pause "; }
		void activate(rust::Str name) override { calls += std::string(name) + " "; }
		void finish() override { calls += "finish "; }
	} host;
	host.live.name = "graphic/stereo3d";
	auto intro = menus::intro();
	settings::Menu section{};
	section.items.push_back(rust::String("graphic/stereo3d"));
	intro->bind({}, {&section, 1}, *settings::registry());
	using Button = input::NavButton;
	for (auto button : {Button::DOWN, Button::DOWN, Button::START, Button::START}) {
		intro->dispatch(host, button);
	}
	EXPECT_THROW(intro->dispatch(host, Button::START), rust::Error);
	EXPECT_FALSE(host.live.value.current.flag);
	EXPECT_EQ(std::string(host.live.previous), "Disabled");
	desktop::ScreenInput key{};
	key.modified = key.alt = true;
	key.code = 21;
	menus::paths_key(host, key);
	key.pressed = true;
	menus::paths_key(host, key);
	key.code = 22;
	intro->key(host, key);
	key.alt = false;
	menus::paths_key(host, key);
	EXPECT_EQ(host.calls, "shaders reset-system save-system save ");
}
