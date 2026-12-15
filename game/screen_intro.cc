#include "screen_intro.hh"

#include "fs.hh"
#include "audio.hh"
#include "i18n.hh"
#include "controllers.hh"
#include "theme.hh"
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
	theme = std::make_unique<ThemeIntro>();
}

void ScreenIntro::exit() {
	m_images = {};
	m_values.clear();
	theme.reset();
}

settings::Item* ScreenIntro::setting(menus::IntroItem const& item) const {
	return item.kind == menus::ItemKind::Setting ? m_values.at(item.binding) : nullptr;
}

std::string ScreenIntro::title(menus::IntroItem const& item) const {
	auto* value = setting(item);
	if (!value) return std::string(item.caption.name);
	auto desc = std::string(value->short_desc);
	if (desc.empty()) return displayValue(*value);
	return desc;
}

void ScreenIntro::manageEvent(input::Action const& event) {
	MenuSettings settings(getGame(), m_audio, &m_values);
	try { m_intro->dispatch(settings, event.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenIntro::screenInput(desktop::ScreenInput const& event) {
	MenuSettings settings(getGame(), m_audio, &m_values);
	try { m_intro->key(settings, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

struct ScreenIntro::Painter final: menus::IntroPainter {
	ScreenIntro& screen;
	Window& window;
	ThemeIntro& theme;
	std::optional<ColorTrans> fade;

	explicit Painter(ScreenIntro& s): screen(s), window(s.getGame().getWindow()), theme(*s.theme) {}

	void background(display::Matrix const& matrix) override {
		ColorTrans color(window, matrix);
		theme.bg.draw(window);
	}
	void artwork(std::size_t index) override { screen.m_images.at(index)->draw(window); }
	void comment(menus::IntroItem const& item) override {
		auto* value = screen.setting(item);
		theme.comment_bg.dimensions.center(0.0f).screen_bottom(-0.01f);
		theme.comment_bg.draw(window);
		theme.comment.dimensions.left_at(-0.48f).screen_bottom(-0.028f);
		theme.comment.draw(window, _(value ? std::string(value->long_desc) : std::string(item.caption.comment)));
	}
	void help() override {
		theme.short_comment_bg.dimensions.stretch(theme.short_comment.w() + 0.065f, 0.025f);
		theme.short_comment_bg.dimensions.left_at(-0.54f).screen_bottom(-0.054f);
		theme.short_comment_bg.draw(window);
		theme.short_comment.dimensions.left_at(-0.48f).screen_bottom(-0.067f);
		theme.short_comment.draw(window, _("Ctrl + S to save, Ctrl + R to reset defaults"));
	}
	void size_highlight(float width, float height) override {
		auto& area = theme.back_h.dimensions;
		area.fixed_height(height);
		area.stretch(width, area.height);
	}
	bool adjustable(std::size_t binding) const override { return screen.m_values.at(binding)->adjustable(); }
	void begin_row(float alpha) override { fade.emplace(window, Color::alpha(alpha)); }
	void highlight(float x, float y) override {
		theme.back_h.dimensions.left_at(x).center(y);
		theme.back_h.draw(window);
	}
	float option(menus::IntroItem const& item, menus::Row const& row, float x, float opacity) override {
		ColorTrans tint(window, Color::alpha(opacity));
		if (row.selected) {
			theme.option_selected.dimensions.left_at(x).center(row.y);
			theme.option_selected.draw(window, _(screen.title(item)));
			return theme.option_selected.w();
		}
		return drawOption(window, *theme.options, _(screen.title(item)), textures::layout(0).left_at(x).center(row.y));
	}
	void value(std::size_t binding, float x, float y) override {
		theme.option_selected.dimensions.left_at(x).center(y);
		theme.option_selected.draw(window, "<  " + _(displayValue(*screen.m_values.at(binding))) + "  >");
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
	auto keys = m_intro->configure({{
		{translate_noop("Perform"), translate_noop("Start performing!")},
		{translate_noop("Practice"), translate_noop("Check your skills or test the microphones.")},
		{translate_noop("Configure"), translate_noop("Configure audio and game options.")},
		{translate_noop("Quit"), translate_noop("Leave the game.")}
	}}, {configMenu.data(), configMenu.size()});
	m_values.clear();
	m_values.reserve(keys.size());
	for (auto const& key: keys) m_values.push_back(&config[std::string(key)]);
}

#ifdef USE_WEBSERVER

void ScreenIntro::draw_webserverNotice() {
	auto& window = getGame().getWindow();
	if (m_intro->notice(webserversetting)) {
		std::stringstream m_webserverStatusString;
		std::string message = getGame().subscribeWebserverMessages();
		m_webserverStatusString << _("Webserver active!\n connect to this computer\nusing: ") << message;
		theme->WebserverNotice.draw(window, m_webserverStatusString.str());
	}
}

#else
void ScreenIntro::draw_webserverNotice() {}
#endif
