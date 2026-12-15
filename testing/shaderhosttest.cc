#include "game/assets.hh"
#include "performous-core/src/shader.rs.h"
#include <gtest/gtest.h>
#include <memory>
#include <vector>

namespace {
	assets::Installation const& resources() {
		static auto paths = [] {
			assets::SystemPaths root{};
			auto base = fs::absolute(fs::path(REPLAY_DIR) / "../..").lexically_normal();
			for (auto b: base.u8string()) root.base.bytes.push_back(static_cast<std::uint8_t>(b));
			for (auto b: (base / "data").u8string()) root.share.bytes.push_back(static_cast<std::uint8_t>(b));
			return assets::open_installation(std::move(root));
		}();
		return *paths;
	}

	struct Calls {
		bool compile = true;
		bool link = true;
		unsigned stage = 0, program = 100, queries = 0;
		std::vector<unsigned> attached, detached, stages, programs, bindings;
	};

	struct TestDriver final: shaders::Driver {
		Calls& calls;
		explicit TestDriver(Calls& state): calls(state) {}
		unsigned error() const noexcept override { return 0; }
		unsigned new_stage(unsigned) const noexcept override { return ++calls.stage; }
		void upload(unsigned, rust::Slice<std::uint8_t const> bytes) const override {
			ASSERT_GT(bytes.size(), 18u);
			EXPECT_EQ(bytes[bytes.size() - 1], 0);
			std::string code(bytes.begin(), bytes.end() - 1);
			EXPECT_EQ(code.find("#version 330 core"), 0u);
			EXPECT_EQ(code.find('\0'), std::string::npos);
		}
		void compile(unsigned) const noexcept override {}
		bool compiled(unsigned) const noexcept override { return calls.compile; }
		unsigned new_program() const noexcept override { return ++calls.program; }
		void attach(unsigned, unsigned stage) const noexcept override { calls.attached.push_back(stage); }
		void link(unsigned) const noexcept override {}
		void detach(unsigned, unsigned stage) const noexcept override { calls.detached.push_back(stage); }
		bool linked(unsigned) const noexcept override { return calls.link; }
		rust::Vec<std::uint8_t> info(unsigned) const override { return {}; }
		void activate(unsigned, bool) const noexcept override {}
		void bind_block(unsigned, rust::Str, unsigned slot, std::size_t offset, std::size_t size) const override {
			calls.bindings.push_back(slot);
			EXPECT_EQ(offset, (slot - 7) * 256u);
			EXPECT_GT(size, 0u);
		}
		int location(unsigned, rust::Str name) const override {
			++calls.queries;
			return name == "missing" ? -1 : 7;
		}
		void delete_stage(unsigned id) const noexcept override { calls.stages.push_back(id); }
		void delete_program(unsigned id) const noexcept override { if (id) calls.programs.push_back(id); }
	};
}

TEST(ShaderPrograms, FailedCompileReleasesTheRejectedStage) {
	Calls calls;
	calls.compile = false;
	{
		auto programs = shaders::programs(std::make_unique<TestDriver>(calls));
		EXPECT_THROW(programs->build(false, display::uniforms(256), resources(), "default"), rust::Error);
	}
	EXPECT_EQ(calls.stages, std::vector<unsigned>{1});
	EXPECT_TRUE(calls.programs.empty());
}

TEST(ShaderPrograms, FailedLinkDetachesEveryStageBeforeCleanup) {
	Calls calls;
	calls.link = false;
	auto programs = shaders::programs(std::make_unique<TestDriver>(calls));
	EXPECT_THROW(programs->build(false, display::uniforms(256), resources(), "default"), rust::Error);
	EXPECT_EQ(calls.attached, (std::vector<unsigned>{1, 2}));
	EXPECT_EQ(calls.detached, calls.attached);
	programs->reset();
	EXPECT_EQ(calls.stages, calls.attached);
	EXPECT_EQ(calls.programs, std::vector<unsigned>{101});
}

TEST(ShaderPrograms, StereoResetRebuildsProgramsAndDropsCachedLocations) {
	Calls calls;
	auto programs = shaders::programs(std::make_unique<TestDriver>(calls));
	auto handles = programs->build(true, display::uniforms(256), resources(), "default");
	EXPECT_EQ(handles.color, 101u);
	EXPECT_EQ(handles.texture, 102u);
	EXPECT_EQ(handles.object, 103u);
	EXPECT_EQ(handles.dance, 104u);
	EXPECT_EQ(calls.attached, (std::vector<unsigned>{1,5,6,2,7,8,3,9,10,4,11,12}));
	EXPECT_EQ(calls.detached, calls.attached);
	EXPECT_EQ(calls.bindings.size(), 16u);
	EXPECT_EQ(programs->uniform("texture", "test"), 7);
	EXPECT_EQ(programs->uniform("texture", "test"), 7);
	EXPECT_EQ(calls.queries, 1u);
	EXPECT_THROW(programs->uniform("texture", "missing"), rust::Error);
	programs->reset();
	EXPECT_EQ(calls.programs.size(), 4u);
	EXPECT_EQ(calls.stages.size(), 12u);
	handles = programs->build(false, display::uniforms(256), resources(), "default");
	EXPECT_EQ(handles.texture, 106u);
	EXPECT_EQ(programs->uniform("texture", "test"), 7);
	EXPECT_EQ(calls.queries, 3u);
}
