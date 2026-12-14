#include "game.hh"

#include "audio.hh"
#include "configuration.hh"
#include "fs.hh"
#include "graphic/glutil.hh"
#include "graphic/color_trans.hh"
#include "log.hh"
#include "screen.hh"
#include "rust/cxx.h"

#include <thread>
#include <stdexcept>
#include <cstdlib>

Game::Game(Window& window):
  m_window(window),
  m_textMessage(findFile("message_text.svg"), config["graphic/text_lod"].f()),
  m_logo(findFile("logo.svg"))
{
	SpdLogger::notice(LogSystem::AUDIO, "Starting the audio subsystem (errors printed on console may be ignored).");
	m_textMessage.dimensions.middle().center(-0.05f);
}

void Game::addScreen(std::unique_ptr<Screen> screen) {
	auto name = screen->getName();
	screens.push_back(std::move(screen));
	if (!m_state->register_screen(rust::String(name))) screens.pop_back();
}

void Game::activateScreen(std::string const& name) {
	try { m_state->activate(name); }
	catch (rust::Error const& e) { throw std::invalid_argument(e.what()); }
}

void Game::updateScreen() {
	auto next = m_state->next_screen();
	if (!next.present) return;
	if (auto screen = getCurrentScreen()) screen->exit();
	m_state->entered({});  // A failed enter must leave no active screen.
	screens.at(next.index)->enter();
	m_state->entered(next);
}

Screen* Game::getCurrentScreen() {
	auto current = m_state->current();
	return current.present ? screens.at(current.index).get() : nullptr;
}

Screen* Game::getScreen(std::string const& name) {
	try { return screens.at(m_state->find(name)).get(); }
	catch (rust::Error const& e) { throw std::invalid_argument(e.what()); }
}

void Game::prepareScreen() {
	getCurrentScreen()->prepare();
}

void Game::drawScreen() {
	getCurrentScreen()->draw();
	drawLogo();
	drawNotifications();
}

void Game::loading(std::string const& message, float progress) {
	flashMessage(std::string(m_state->loading(message, progress)), 0.0f, 0.5f, 0.2f);
	m_window.blank();
	m_window.render(*this, [this] { drawLoading(); });
	m_window.swap();
}

void Game::drawLoading() {
	drawLogo();
	drawNotifications();
	auto bar = m_state->loading_bar();
	ColorTrans c(m_window, Color(0.2f, 0.7f, 0.7f, bar.alpha));
	UseShader shader(getShader(m_window, "color"));
	for (std::size_t i = 0; i < bar.count; ++i) {
		float cx = bar.centers[i];
		float cy = 0;
		float r = bar.radius;
		glutil::VertexArray va;
		va.vertex(cx - r, cy + r);
		va.vertex(cx + r, cy + r);
		va.vertex(cx - r, cy - r);
		va.vertex(cx + r, cy - r);
		va.draw(GL_TRIANGLE_STRIP);
	}
}

void Game::fatalError(std::string const& message) {
	dialog("FATAL ERROR\n\n" + message);
	m_window.blank();
	m_window.render(*this, [this] { drawNotifications(); });
	m_window.swap();
	std::this_thread::sleep_for(4s);
}

void Game::flashMessage(std::string const& message, float fadeIn, float hold, float fadeOut) {
	m_message = message;
	m_state->flash(fadeIn, hold, fadeOut);
}

void Game::dialog(std::string const& text) {
	m_state->dialog();
	m_dialog = std::make_unique<Dialog>(text);
}

bool Game::closeDialog() {
	bool ret = !!m_dialog;
	m_dialog.reset();
	return ret;
}

void Game::drawLogo() {
	m_logo.dimensions.fixedHeight(0.1f).left(-0.45f).screenTop(m_state->logo_y());
	m_logo.draw(m_window);
}

void Game::drawNotifications() {
	auto flash = m_state->message();
	if (flash.visible) {
		ColorTrans c(m_window, Color::alpha(flash.alpha));
		m_textMessage.draw(m_window, m_message);
	}
	// Dialog
	if (m_dialog) {
		m_dialog->draw(m_window);
		if (m_state->dialog_expired()) closeDialog();
	}
}

void Game::finished() {
	m_state->finish();
}

Game::~Game() {
	if (auto screen = getCurrentScreen()) screen->exit();
}

bool Game::isFinished() {
	return m_state->finished();
}
