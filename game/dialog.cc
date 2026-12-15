#include "dialog.hh"

#include "configuration.hh"
#include "fs.hh"
#include "graphic/color_trans.hh"
#include "graphic/glutil.hh"
#include "graphic/window.hh"
#include "opengl_text.hh"
#include "performous-core/src/game.rs.h"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	struct Panel final: desktop::DialogView {
		Window& window;
		Texture box{findFile("warning.svg")};
		notegraph::Label text = notegraph::load_label(TextRenderer{}, "dialog_txt.svg", config["graphic/text_lod"].f());

		explicit Panel(Window& target): window(target) {}

		void paint(Bytes bytes, desktop::DialogLayout const& layout) override {
			box.dimensions.fixed_height(layout.height).right_at(layout.right).screen_top(layout.top);
			box.draw(window);
			text.dimensions.right_at(layout.text_right).screen_top(layout.text_top);
			text.draw_bytes(TextRenderer{}, window, bytes);
		}
	};

	struct Painter final: desktop::BannerPainter {
		Window& window;
		notegraph::Label message = notegraph::load_label(TextRenderer{}, "message_text.svg", config["graphic/text_lod"].f());
		Texture brand{findFile("logo.svg")};

		explicit Painter(Window& target): window(target) {
			message.dimensions.centered(0.0f, -0.05f);
		}

		std::unique_ptr<desktop::DialogView> open() const override {
			return std::make_unique<Panel>(window);
		}

		void logo(float y) override {
			brand.dimensions.fixed_height(0.1f).left_at(-0.45f).screen_top(y);
			brand.draw(window);
		}

		void flash(Bytes bytes, float alpha) override {
			ColorTrans color(window, Color::alpha(alpha));
			message.draw_bytes(TextRenderer{}, window, bytes);
		}

		void progress(rust::Slice<textures::Vertex const> markers, float alpha) override {
			ColorTrans color(window, Color(0.2f, 0.7f, 0.7f, alpha));
			UseShader shader(window.programs().color);
			glutil::drawVertices(GL_TRIANGLES, markers.data(), static_cast<GLsizei>(markers.size()));
		}
	};
}

std::unique_ptr<desktop::BannerPainter> makeBanners(Window& window) {
	return std::make_unique<Painter>(window);
}
