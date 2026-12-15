#pragma once

#include "rust/cxx.h"

namespace library { struct Chart; }
namespace playback { struct Output; }

namespace sing {
	struct Stage;

	// Lives on the stack during enter(). Progress can dispatch input and
	// draw the current screen before returning to the loader.
	struct Loader {
		virtual ~Loader() = default;
		virtual Stage& runtime() noexcept = 0;
		virtual library::Chart const& chart() const noexcept = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual void progress(rust::Str, float) = 0;
		virtual bool option(rust::Str) const = 0;
		virtual void camera() = 0;
		virtual void video() = 0;
		virtual void graphics() = 0;
		virtual void notes() = 0;
		virtual void return_to_songs() = 0;
		virtual void warning(rust::Str) = 0;
		virtual rust::String label(rust::Str) const = 0;
		virtual void voices() = 0;
		virtual void hide_logo() = 0;
	};
}
