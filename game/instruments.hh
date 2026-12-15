#pragma once

#include "rust/cxx.h"
#include <cstdint>

namespace input { enum class DevType: std::uint32_t; }

class Window;
namespace charts { struct VocalLine; }
namespace notegraph {
	enum class SingerPosition: std::uint8_t;
	struct Line;
}

namespace sing {
	struct SingerView {
		virtual ~SingerView() = default;
		virtual charts::VocalLine const& part() const = 0;
		virtual void staff(Window&, double time, notegraph::SingerPosition) = 0;
		virtual void lyric(Window&, notegraph::Line const&) = 0;
		virtual void drawScore(Window&, notegraph::SingerPosition) = 0;
	};

	// Owned by the band's Rust vector. All callbacks stay on the drawing thread.
	struct InstrumentView {
		virtual ~InstrumentView() = default;
		virtual bool dead() const = 0;
		virtual bool joining(double time) const = 0;
		virtual bool menuOpen() const = 0;
		virtual void closeMenu() = 0;
		virtual void drawMenu() = 0;
		virtual void engine() = 0;
		virtual void position(float center, float width) = 0;
		virtual void draw(double time) = 0;
		virtual double correctness() const = 0;
		virtual double getWhammy() const = 0;
		virtual rust::String trackLabel() const = 0;
		virtual rust::String modeTitle() const = 0;
		virtual unsigned getScore() const = 0;
		virtual input::DevType getGraphType() const = 0;
	};
}

namespace textures { struct Layout; struct Vertex; }

namespace microphone {
	struct LevelMeter {
		virtual ~LevelMeter() = default;
		virtual textures::Layout& meter_area() noexcept = 0;
		virtual void level(Window&, float value) = 0;
	};
	struct PracticePainter {
		virtual ~PracticePainter() = default;
		virtual textures::Layout& glyph_area(bool sharp) noexcept = 0;
		virtual void glyph(Window&, bool sharp) = 0;
		virtual void caption(Window&, rust::Slice<std::uint8_t const>) = 0;
	};
}

namespace instrument {
	struct Change;
	struct MenuActions {
		virtual ~MenuActions() = default;
		virtual void saveReport() = 0;
		virtual void activate(rust::Str) = 0;
		virtual Change adjustment() = 0;
		virtual void finalizeTrackChange() = 0;
		virtual bool selectLevel(int level) = 0;
		virtual void rejoin() = 0;
		virtual void updateJoinMenu() = 0;
	};

	struct Tint;
	struct TailRow;
	struct NeckPainter {
		using Vertices = rust::Slice<textures::Vertex const>;
		virtual ~NeckPainter() = default;
		virtual void board(Vertices) = 0;
		virtual void bar(Tint, Vertices) = 0;
		virtual void button(float x, float y, Tint, float brightness) = 0;
		virtual void begin_notes() = 0;
		virtual void fill(Vertices) = 0;
		virtual double begin_tail(bool glow) = 0;
		virtual void shake(rust::Slice<TailRow>) const noexcept = 0;
		virtual void tail(Vertices) = 0;
		virtual void head(float x, float y, float scale, Tint) = 0;
		virtual void cap(float x, float y, float scale, float brightness) = 0;
		virtual void end_notes() noexcept = 0;
		virtual void flames(bool powered, Vertices) = 0;
		virtual void begin_meter() = 0;
		virtual void meter(Vertices) = 0;
	};

	struct BandSignals {
		virtual ~BandSignals() = default;
		virtual bool paused() const noexcept = 0;
		virtual double noise() const noexcept = 0;
		virtual std::uint32_t random_index() const noexcept = 0;
		virtual void sample(rust::Str name) const = 0;
		virtual rust::String message(rust::Str key) const = 0;
		virtual void drum_hit(double time, std::uint32_t layer, std::uint32_t fret) const = 0;
	};

	struct Popup;
	struct PopupPainter {
		using Text = rust::Slice<std::uint8_t const>;
		virtual ~PopupPainter() = default;
		virtual void show_popup(Popup const&, Tint, Text message, Text info) = 0;
	};

	struct MenuPainter {
		using Text = rust::Slice<std::uint8_t const>;
		virtual ~MenuPainter() = default;
		virtual void key_hint(Text, textures::Layout const&) = 0;
		virtual void arrow(std::size_t, textures::Layout const&) = 0;
		virtual float label(Text, textures::Layout const&, float alpha, bool selected) = 0;
		virtual void comment(Text) = 0;
	};
}

namespace dance {
	enum class ArrowSkin: std::uint8_t;
	struct Sprite;
	struct Feedback;
	struct TrackPainter {
		using Vertices = rust::Slice<textures::Vertex const>;
		virtual ~TrackPainter() = default;
		virtual void beats(Vertices) = 0;
		virtual void cursors(rust::Slice<Sprite const>) = 0;
		virtual void arrow(Sprite const&, ArrowSkin, Vertices tail) = 0;
		virtual void rank(Feedback const&, float x, float y, bool translate) = 0;
	};
}
