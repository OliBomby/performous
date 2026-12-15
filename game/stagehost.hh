#pragma once

#include "rust/cxx.h"

namespace input { struct Router; }
namespace playlist { struct NowPlaying; }
namespace notegraph { struct Painter; }
namespace settings { struct Item; struct Registry; }
namespace library { struct Chart; }
namespace playback { struct Output; }
namespace microphone { struct Inputs; }
namespace vocals { struct Singers; }
namespace devices { struct Session; }
namespace highscores { struct Board; struct Store; }

namespace sing {
	struct BandCanvas;
	struct StagePass;
	struct StageUpdate;
	struct VocalScoring;
	struct TimerInputs;
	struct ChartLoad;
	struct MixInputs;
	struct Stage;

	// The desktop owns the stage adapter. A loading pass only draws banners.
	struct StageHost {
		virtual ~StageHost() = default;
		virtual settings::Registry const& settings() const noexcept = 0;
		virtual void update(Stage&, StageUpdate const&) = 0;
		virtual void paint(Stage&, StagePass const&) = 0;
		virtual VocalScoring scoring() noexcept = 0;
		virtual TimerInputs timer_inputs() const noexcept = 0;
		virtual library::Chart const& chart() const noexcept = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual void progress(Stage const&, rust::Str, float) = 0;
		virtual bool camera_enabled() const noexcept = 0;
		virtual ChartLoad chart_load() noexcept = 0;
		virtual void activate(rust::Str) = 0;
		virtual void warning(rust::Str) = 0;
		virtual rust::String label(rust::Str) const = 0;
		virtual MixInputs mix_inputs() noexcept = 0;
		virtual input::Router& router() noexcept = 0;
		virtual void join_hint(rust::Str) = 0;
		virtual notegraph::Painter const& painter() const = 0;
		virtual BandCanvas band_canvas() = 0;
		virtual bool empty_results(Stage const&) const = 0;
		virtual void mark_broken(bool) = 0;
		virtual bool post_scores() = 0;
		virtual playlist::NowPlaying& playing() noexcept = 0;
		virtual void flash(rust::Str) = 0;
	};
}
