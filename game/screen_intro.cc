#include "screen_intro.hh"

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

	bool warn = m_intro->open(m_audio, TextRenderer{});
	if (warn) getGame().dialog(std::string(_("No playback devices could be used.\n")) + _("\nPlease configure some before playing."));
	reloadGL();
	webserversetting = config["game/webserver_access"].ui();
	m_audio.output().trigger("notice.ogg");
}

void ScreenIntro::reloadGL() {
	m_intro->reload(TextRenderer{});
}

void ScreenIntro::exit() {
	m_intro->unbind();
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

#if 0 // Translation keys used in the Rust configuration menu
_("Perform") _("Start performing!")
_("Practice") _("Check your skills or test the microphones.")
_("Configure") _("Configure audio and game options.")
_("Quit") _("Leave the game.")
_("Ctrl + S to save, Ctrl + R to reset defaults")
#endif

void ScreenIntro::draw() {
	glutil::GLErrorChecker glerror("ScreenIntro::draw()");
	try { m_intro->paint(TextRenderer{}, getGame().getWindow(), configLabels(), SDL_GetTicks()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	draw_webserverNotice();
}

#ifdef USE_WEBSERVER

void ScreenIntro::draw_webserverNotice() {
	auto& window = getGame().getWindow();
	if (m_intro->notice(webserversetting)) {
		std::stringstream m_webserverStatusString;
		std::string message = getGame().subscribeWebserverMessages();
		m_webserverStatusString << _("Webserver active!\n connect to this computer\nusing: ") << message;
		m_intro->draw_notice(TextRenderer{}, window, m_webserverStatusString.str());
	}
}

#else
void ScreenIntro::draw_webserverNotice() {}
#endif
