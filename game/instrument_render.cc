#include "instruments.hh"

#include "assets.hh"
#include "config.hh"
#include "game.hh"
#include "graphic/glutil.hh"
#include "graphic/text_renderer.hh"
#include "i18n.hh"
#include "log.hh"
#include "opengl_text.hh"
#include "performous-core/src/sing.rs.h"
#include "texture.hh"

#include <cstdlib>
#include <optional>

#if 0 // Translation keys selected by the Rust instrument menus.
_("Ready!") _("Start performing!") _("Select track") _("Select difficulty")
_("Lefty-mode") _("Toggle lefty-mode") _("ON") _("OFF")
_("Quit") _("Exit to song browser") _("Resume") _("Back to performing!")
_("Save for a bug report") _("Save this game so that it\ncan be attached to a bug report")
_("Rejoin") _("Change selections") _("Restart") _("Start the song\nfrom the beginning")
_("Streak!") _("STOP!")
_("Kids") _("Easy") _("Medium") _("Hard") _("Expert")
_("God Mode\nActivated!") _("Mistakes ignored!")
_("God Mode Ready!") _("Drum Fill!") _("Solo!")
_("Beginner") _("Easy") _("Medium") _("Hard") _("Challenge")
_("Perfect!") _("Excellent!-") _("Great!-") _(" Good!- ") _("  OK!-  ") _("Late!-")
_("-Excellent!") _("-Great!") _(" -Good! ") _("  -OK!  ") _("-Early!") _("Way off!")
#endif

namespace {
	// Each call borrows the window only while issuing GL commands. The
	// guards restore depth and shader state on all exits from the draw.
	struct Batch final: instrument::Primitives {
		std::optional<glutil::GLErrorChecker> check;
		std::optional<glutil::UseDepthTest> test;
		std::optional<UseTexture> texture;
		std::optional<UseShader> shader;

		void check_draw(bool drawing) override {
			if (drawing) check.emplace("GuitarGraph::draw");
			else check.reset();
		}
		void bind(Window& window, Texture const& image) override { texture.emplace(window, image); }
		void solid(Window& window) override { shader.emplace(window.programs().color); }
		void release() noexcept override {
			shader.reset();
			texture.reset();
		}
		void depth(bool enabled) override {
			if (enabled) test.emplace();
			else test.reset();
		}
		void strip(Vertices vertices, bool flat) const override {
			if (flat) glDisable(GL_DEPTH_TEST);
			glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
			if (flat) glEnable(GL_DEPTH_TEST);
		}
		void triangles(Vertices vertices) const override {
			glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
		}
		void object(Window& window, Vertices vertices) const override {
			UseShader use(window.programs().object);
			triangles(vertices);
		}
		void shake(rust::Slice<instrument::TailRow> rows) const noexcept override {
			for (auto& row: rows) if (row.shake) {
				for (auto& value: row.noise) value = float(std::rand()) / float(RAND_MAX) - 0.5f;
			}
		}
	};

	struct BandSignals final: instrument::BandSignals {
		explicit BandSignals(playback::Output const& output): audio(output) {}
		bool paused() const noexcept override { return audio.paused(); }
		double noise() const noexcept override { return std::rand() / double(RAND_MAX); }
		void drum_hit(double time, std::uint32_t layer, std::uint32_t fret) const override {
			SpdLogger::debug(LogSystem::INSTRUMENTS, "DrumHit={}, Layer={}, Fret={}.", time, layer, fret);
		}
		std::uint32_t random_index() const noexcept override { return std::rand(); }
		void sample(rust::Str name) const override { audio.trigger(rust::String(name.data(), name.size())); }
		rust::String message(rust::Str key) const override { return _(std::string(key)); }
		playback::Output const& audio;
	};

	struct Commands final: instrument::Commands {
		explicit Commands(Game& owner): game(owner) {}
		void activate(rust::Str name) const override { game.activateScreen(std::string(name)); }
		void saved(rust::Slice<std::uint8_t const> name) const override {
			auto file = assets::path(name);
			SpdLogger::notice(LogSystem::INSTRUMENTS, "Game report saved, path={}", file);
			game.flashMessage(_("Saved for a bug report:") + std::string("\n") + file.filename().string());
		}
		void failed(rust::Str message) const override {
			SpdLogger::error(LogSystem::INSTRUMENTS, "Cannot save the game report: {}", std::string(message));
			game.flashMessage(_("Could not save the game for a bug report"));
		}
		Game& game;
	};
}

void drawInstruments(Game& game, sing::Stage& stage, playback::Output const& output, library::Chart const& chart, double time) {
	Batch batch;
	stage.draw_band(game.getWindow(), batch, {TextRenderer{}, output, chart, BandSignals(output), Commands(game), VERSION}, time);
}
