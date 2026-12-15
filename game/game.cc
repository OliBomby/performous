#include "game.hh"

#include "audio.hh"
#include "configuration.hh"
#include "assets.hh"
#include "log.hh"
#include "screen.hh"
#include "rust/cxx.h"

#include <stdexcept>

Game::Game(Window& window):
  m_window(window),
  m_banners(desktop::banners(TextRenderer{}))
{
	SpdLogger::notice(LogSystem::AUDIO, "Starting the audio subsystem (errors printed on console may be ignored).");
}

void Game::activateScreen(rust::Str name) {
	try { m_state->activate(name); }
	catch (rust::Error const& e) { throw std::invalid_argument(e.what()); }
}

Screen* Game::getCurrentScreen() {
	return m_state->current_screen().get();
}

void Game::drawScreen(desktop::Layer layer) {
	if (layer == desktop::Layer::Screen) getCurrentScreen()->draw();
	m_banners->draw(TextRenderer{}, m_window, layer);
}

void Game::loading(std::string const& message, float progress) {
	m_banners->load_message(message, progress);
	m_window.blank();
	m_window.render(*this, desktop::Layer::Loading);
	m_window.swap();
}

void Game::flashMessage(std::string const& message, float fadeIn, float hold, float fadeOut) {
	m_banners->flash_message(assets::bytes(message), fadeIn, hold, fadeOut);
}

void Game::flashSetting(rust::Str key) {
	m_banners->flash_option(config[key], configLabels());
}

void Game::dialog(std::string const& text) {
	m_banners->open_dialog(TextRenderer{}, assets::bytes(text));
}

bool Game::closeDialog() {
	return m_banners->close_dialog();
}

Game::~Game() {
	if (auto screen = getCurrentScreen()) screen->exit();
}
