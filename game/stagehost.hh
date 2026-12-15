#pragma once

#include "rust/cxx.h"

namespace input { struct Router; struct Claim; }
namespace settings { struct Edit; }
namespace library { struct Chart; }
namespace playback { struct Output; }
namespace microphone { struct Inputs; }
namespace vocals { struct Singers; }
namespace devices { struct Session; }
namespace highscores { struct Board; }

namespace textures { struct Quad; }
namespace sing {
	struct Layers;
	struct Hud;
	struct VocalScene;
	struct Stage;

	// Each call gets a distinct stack adapter. Progress can dispatch input and
	// draw the current screen before returning to the loader.
	struct StageHost {
		virtual ~StageHost() = default;
		virtual Stage const& state() const noexcept = 0;
		virtual void prepare_video(double time) = 0;
		virtual double video_delay() const = 0;
		virtual Layers begin_background() = 0;
		virtual void fill_background(textures::Quad const&) = 0;
		virtual void draw_background() = 0;
		virtual void draw_camera() = 0;
		virtual float draw_video(double time) = 0;
		virtual void finish_background(float offset) = 0;
		virtual void update_scores() = 0;
		virtual std::uint32_t karaoke_mode() const = 0;
		virtual bool progressive() const = 0;
		virtual bool microphones() const = 0;
		virtual void draw_singers(VocalScene) = 0;
		virtual void draw_timer(Hud const&) = 0;
		virtual Stage& runtime() noexcept = 0;
		virtual library::Chart const& chart() const noexcept = 0;
		virtual playback::Output const& output() const noexcept = 0;
		virtual void progress(rust::Str, float) = 0;
		virtual bool option(rust::Str) const = 0;
		virtual bool camera() = 0;
		virtual void video() = 0;
		virtual void graphics() = 0;
		virtual void notes() = 0;
		virtual void activate(rust::Str) = 0;
		virtual void warning(rust::Str) = 0;
		virtual rust::String label(rust::Str) const = 0;
		virtual void voices() = 0;
		virtual void hide_logo() = 0;
		virtual bool results() const noexcept = 0;
		virtual void help(float alpha) = 0;
		virtual void mix(bool mute) = 0;
		virtual input::Router& router() noexcept = 0;
		virtual void join_hint(rust::Str) = 0;
		virtual void play_instruments(double) = 0;
		virtual void add_instrument(input::Claim) = 0;
		virtual void grade() = 0;
		virtual std::uint32_t results_timeout() const = 0;
		virtual bool empty_results() const = 0;
		virtual void draw_results() = 0;
		virtual void draw_instrument_menus() = 0;
		virtual void draw_stage_menu() = 0;
		virtual void draw_title() = 0;
		virtual void setup_vocals() = 0;
		virtual void mark_broken() = 0;
		virtual bool post_scores() = 0;
		virtual bool karaoke() const = 0;
		virtual void player_song() = 0;
		virtual void apply(settings::Edit const&) = 0;
		virtual void flash(rust::Str) = 0;
		virtual void pause_camera(bool) = 0;
		virtual void leave() = 0;
		virtual void reload_chart() = 0;
		virtual void reenter() = 0;
		virtual void reset_lyrics() = 0;
	};
}
