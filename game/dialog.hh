#pragma once

#include "rust/cxx.h"
#include <cstdint>
#include <memory>

class Window;
namespace textures { struct Vertex; }

namespace desktop {
	struct DialogLayout;

	struct DialogView {
		virtual ~DialogView() = default;
		virtual void paint(rust::Slice<std::uint8_t const>, DialogLayout const&) = 0;
	};

	struct BannerPainter {
		virtual ~BannerPainter() = default;
		virtual std::unique_ptr<DialogView> open() const = 0;
		virtual void logo(float y) = 0;
		virtual void flash(rust::Slice<std::uint8_t const>, float alpha) = 0;
		virtual void progress(rust::Slice<textures::Vertex const>, float alpha) = 0;
	};
}

std::unique_ptr<desktop::BannerPainter> makeBanners(Window&);
