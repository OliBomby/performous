#include "screen_practice.hh"

#include "audio.hh"
#include "performous-core/src/game.rs.h"
#include "fs.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "progressbar.hh"
#include "game.hh"

namespace {
	struct Meter final: microphone::LevelMeter {
		ProgressBar bar{findFile("vumeter_bg.svg"), findFile("vumeter_fg.svg"), ProgressBar::Mode::VERTICAL, 0.136f, 0.023f};
		textures::Layout& meter_area() noexcept override { return bar.dimensions; }
		void level(Window& window, float value) override { bar.draw(window, value); }
	};

	struct Painter final: microphone::PracticePainter {
		explicit Painter(notegraph::PracticeTheme& theme): theme(theme) {}
		notegraph::PracticeTheme& theme;
		Texture& texture(bool sharp) { return sharp ? *theme.sharp : *theme.note; }
		textures::Layout& glyph_area(bool sharp) noexcept override { return texture(sharp).dimensions; }
		void glyph(Window& window, bool sharp) override { texture(sharp).draw(window); }
		void caption(Window& window, rust::Slice<std::uint8_t const> text) override {
			theme.note_txt.draw_bytes(TextRenderer{}, window, text);
		}
	};
}

ScreenPractice::ScreenPractice(Game& game, devices::Session& audio):
  Screen(game), m_audio(audio)
{}

void ScreenPractice::enter() {
	playTheme(m_audio, findFile("practice.ogg"), false);
	for (std::size_t count = m_audio.inputs().count(); count; --count)
		m_panel->add_meter(std::make_unique<Meter>());
	reloadGL();
	getGame().controllers->router().enable_devices(true);
}

void ScreenPractice::reloadGL() {
	theme = std::make_unique<notegraph::PracticeTheme>(notegraph::practice_theme(TextRenderer{}));
}

void ScreenPractice::exit() {
	getGame().controllers->router().enable_devices(false);
	m_panel->clear();
	theme.reset();
}

void ScreenPractice::manageEvent(input::Action const& event) {
	auto& game = getGame();
	try { game.runtime().practice(game.controllers->router(), m_audio.output(), event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPractice::draw() {
	auto& window = getGame().getWindow();
	theme->bg->draw(window);
	Painter painter(*theme);
	m_panel->draw(m_audio.inputs(), window, painter);
}
