#include "screen_intro.hh"

#include "fs.hh"
#include "audio.hh"
#include "i18n.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "game.hh"

#include <SDL_timer.h>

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

#if 0 // Translation key used in the Rust configuration menu
_("Ctrl + S to save, Ctrl + R to reset defaults")
#endif

struct ScreenIntro::Labels final: menus::IntroLabels {
	rust::Vec<std::uint8_t> formatted(settings::Item const& item) const override {
		auto value = _(displayValue(item));
		rust::Vec<std::uint8_t> bytes;
		bytes.reserve(value.size());
		for (auto c: value) bytes.push_back(static_cast<std::uint8_t>(c));
		return bytes;
	}
};

void ScreenIntro::draw() {
	glutil::GLErrorChecker glerror("ScreenIntro::draw()");
	try { m_intro->paint(TextRenderer{}, getGame().getWindow(), *theme, Labels{}, SDL_GetTicks()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	draw_webserverNotice();
}

void ScreenIntro::populateMenu() {
	m_intro->load_pictures(TextRenderer{});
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
