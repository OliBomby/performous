#pragma once

#include "chrono.hh"
#include "rust/cxx.h"
#include <memory>

class Screen;

namespace input { struct Action; struct Router; }
namespace settings { struct Registry; struct Item; }
namespace playback { struct Output; }
namespace library { struct Progress; }

namespace desktop {
	struct Desktop;
	struct PlatformInput;
	struct ScreenInput;
	enum class ScreenKind: std::uint8_t;
	enum class LoadStep: std::uint8_t;

	inline std::int64_t steady_ticks() noexcept {
		return std::chrono::duration_cast<std::chrono::nanoseconds>(Clock::now().time_since_epoch()).count();
	}

	// All calls stay on the SDL thread. A recoverable failure skips the
	// remaining operations for this frame, including input processing.
	struct FrameHost {
		virtual ~FrameHost() = default;
		virtual void loading(LoadStep step, float progress) noexcept = 0;
		virtual void load_sample(rust::Str name, rust::Str file) noexcept = 0;
		virtual std::unique_ptr<Screen> make_screen(ScreenKind) noexcept = 0;
		virtual void leave_screen(std::size_t index) noexcept = 0;
		virtual void enter_screen(std::size_t index) noexcept = 0;
		virtual void screenshot() = 0;
		virtual void screenshot_notice(bool saved) noexcept = 0;
		virtual void ready() noexcept = 0;
		virtual void save() noexcept = 0;
		virtual bool finished() const noexcept = 0;
		virtual library::Progress const& library_progress() const noexcept = 0;
		virtual void loaded(std::size_t count) noexcept = 0;
		virtual bool begin_frame() noexcept = 0;
		virtual bool draw() noexcept = 0;
		virtual void sync_gpu() noexcept = 0;
		virtual void swap() noexcept = 0;
		virtual bool upload() noexcept = 0;
		virtual bool prepare() noexcept = 0;
		virtual bool flash_fps(rust::Str text) noexcept = 0;
		virtual bool wait_until(std::int64_t deadline) noexcept = 0;
		virtual bool poll_controllers(std::int64_t time) noexcept = 0;
		virtual Desktop& runtime() noexcept = 0;
		virtual PlatformInput poll_input(bool keys_only) = 0;
		virtual void forward(ScreenInput const&) = 0;
		virtual settings::Registry const& settings() const noexcept = 0;
		virtual settings::Item& setting(rust::Str key) = 0;
		virtual void flash_setting(rust::Str key) = 0;
		virtual input::Router& router() noexcept = 0;
		virtual void navigate(input::Action const&) = 0;
		virtual void resize() = 0;
		virtual void frame_error(rust::Str message) noexcept = 0;
	};
}
