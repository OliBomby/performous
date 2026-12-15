#include "screen_intro.hh"

#include "fs.hh"
#include "audio.hh"
#include "i18n.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

#include <SDL_timer.h>
#include <optional>

ScreenIntro::ScreenIntro(Game& game, devices::Session& audio): Screen(game), m_audio(audio) {
}

void ScreenIntro::enter() {
	getGame().showLogo();

	playTheme(m_audio, findFile("menu.ogg"), true);
	bool warn = m_intro->start(m_audio.inputs().playback());
	populateMenu();
	if (warn) getGame().dialog(std::string(_("No playback devices could be used.\n")) + _("\nPlease configure some before playing."));
	reloadGL();
	webserversetting = config["game/webserver_access"].ui();
	m_audio.output().trigger("notice.ogg");
}

void ScreenIntro::reloadGL() {
	theme = std::make_unique<notegraph::IntroTheme>(notegraph::intro_theme(TextRenderer{}));
}

void ScreenIntro::exit() {
	m_images = {};
	m_intro->unbind();
	theme.reset();
}

void ScreenIntro::manageEvent(input::Action const& event) {
	MenuSettings settings(getGame(), m_audio);
	try { m_intro->dispatch(settings, event.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenIntro::screenInput(desktop::ScreenInput const& event) {
	MenuSettings settings(getGame(), m_audio);
	try { m_intro->key(settings, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

struct ScreenIntro::Painter final: menus::IntroPainter {
	ScreenIntro& screen;
	Window& window;
	notegraph::IntroTheme& theme;
	std::optional<ColorTrans> fade;

	explicit Painter(ScreenIntro& s): screen(s), window(s.getGame().getWindow()), theme(*s.theme) {}

	void background(display::Matrix const& matrix) override {
		ColorTrans color(window, matrix);
		theme.bg->draw(window);
	}
	void artwork(std::size_t index) override { screen.m_images.at(index)->draw(window); }
	void comment(rust::Str text) override {
		theme.comment_bg->dimensions.center(0.0f).screen_bottom(-0.01f);
		theme.comment_bg->draw(window);
		theme.comment.dimensions.left_at(-0.48f).screen_bottom(-0.028f);
		theme.comment.draw(TextRenderer{}, window, _(std::string(text)));
	}
	void help() override {
		theme.short_comment_bg->dimensions.stretch(theme.short_comment.size.width + 0.065f, 0.025f);
		theme.short_comment_bg->dimensions.left_at(-0.54f).screen_bottom(-0.054f);
		theme.short_comment_bg->draw(window);
		theme.short_comment.dimensions.left_at(-0.48f).screen_bottom(-0.067f);
		theme.short_comment.draw(TextRenderer{}, window, _("Ctrl + S to save, Ctrl + R to reset defaults"));
	}
	void size_highlight(float width, float height) override {
		auto& area = theme.back_h->dimensions;
		area.fixed_height(height);
		area.stretch(width, area.height);
	}
	rust::Vec<std::uint8_t> formatted(settings::Item const& item) const override {
		auto value = displayValue(item);
		rust::Vec<std::uint8_t> bytes;
		bytes.reserve(value.size());
		for (auto c: value) bytes.push_back(static_cast<std::uint8_t>(c));
		return bytes;
	}
	void begin_row(float alpha) override { fade.emplace(window, Color::alpha(alpha)); }
	void highlight(float x, float y) override {
		theme.back_h->dimensions.left_at(x).center(y);
		theme.back_h->draw(window);
	}
	float option(rust::Slice<std::uint8_t const> title, menus::Row const& row, float x, float opacity) override {
		ColorTrans tint(window, Color::alpha(opacity));
		if (row.selected) {
			theme.option_selected.dimensions.left_at(x).center(row.y);
			theme.option_selected.draw(TextRenderer{}, window, _(nativeText(title)));
			return theme.option_selected.size.width;
		}
		return drawOption(window, *theme.options, _(nativeText(title)), textures::layout(0).left_at(x).center(row.y));
	}
	void value(settings::Item const& item, float x, float y) override {
		theme.option_selected.dimensions.left_at(x).center(y);
		theme.option_selected.draw(TextRenderer{}, window, "<  " + _(displayValue(item)) + "  >");
	}
	void end_row() noexcept override { fade.reset(); }
};

void ScreenIntro::draw() {
	glutil::GLErrorChecker glerror("ScreenIntro::draw()");
	Painter painter(*this);
	try { m_intro->paint(painter, SDL_GetTicks()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	draw_webserverNotice();
}

void ScreenIntro::populateMenu() {
	m_images = {
		std::make_unique<Texture>(findFile("intro_sing.svg")),
		std::make_unique<Texture>(findFile("intro_practice.svg")),
		std::make_unique<Texture>(findFile("intro_configure.svg")),
		std::make_unique<Texture>(findFile("intro_quit.svg"))
	};
	m_intro->bind({{
		{translate_noop("Perform"), translate_noop("Start performing!")},
		{translate_noop("Practice"), translate_noop("Check your skills or test the microphones.")},
		{translate_noop("Configure"), translate_noop("Configure audio and game options.")},
		{translate_noop("Quit"), translate_noop("Leave the game.")}
	}}, config.live->menus(), *config.live);
}

#ifdef USE_WEBSERVER

void ScreenIntro::draw_webserverNotice() {
	auto& window = getGame().getWindow();
	if (m_intro->notice(webserversetting)) {
		std::stringstream m_webserverStatusString;
		std::string message = getGame().subscribeWebserverMessages();
		m_webserverStatusString << _("Webserver active!\n connect to this computer\nusing: ") << message;
		theme->notice.draw(TextRenderer{}, window, m_webserverStatusString.str());
	}
}

#else
void ScreenIntro::draw_webserverNotice() {}
#endif
