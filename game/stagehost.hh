#pragma once

#include "rust/cxx.h"

namespace settings { struct Edit; }
namespace library { struct Chart; }
namespace playback { struct Output; }

namespace sing {
	struct Stage;

	// Each call gets a distinct stack adapter. Progress can dispatch input and
	// draw the current screen before returning to the loader.
	struct StageHost {
		virtual ~StageHost() = default;
		virtual Stage& runtime() noexcept = 0;
		virtual library::Chart const& chart() const noexcept = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual void progress(rust::Str, float) = 0;
		virtual bool option(rust::Str) const = 0;
		virtual bool camera() = 0;
		virtual void video() = 0;
		virtual void graphics() = 0;
		virtual void notes() = 0;
		virtual void return_to_songs() = 0;
		virtual void warning(rust::Str) = 0;
		virtual rust::String label(rust::Str) const = 0;
		virtual void voices() = 0;
		virtual void hide_logo() = 0;
		virtual bool results() const noexcept = 0;
		virtual bool playing_instrument() const noexcept = 0;
		virtual void apply(settings::Edit const&) = 0;
		virtual void flash(rust::Str) = 0;
		virtual void pause_camera(bool) = 0;
		virtual void leave() = 0;
		virtual void reload_chart() = 0;
		virtual void reenter() = 0;
		virtual void reset_lyrics() = 0;
	};
}
