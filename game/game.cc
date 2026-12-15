#include "game.hh"

#include "audio.hh"
#include "configuration.hh"
#include "assets.hh"
#include "unicode.hh"
#include "rust/cxx.h"

#include <stdexcept>

Game::Game(Window& window):
  m_window(window),
  m_session(desktop::open_session(
      {portaudio::apis(), config["audio/backend"], configLabels(), *config.live},
      UnicodeUtil::codecs(), input::ports(), TextRenderer{})) {}

void Game::activateScreen(rust::Str name) {
	try { runtime().activate(name); }
	catch (rust::Error const& e) { throw std::invalid_argument(e.what()); }
}

void Game::loading(rust::Str message, float progress) {
	banners().load_message(message, progress);
	m_window.render(*this, desktop::Layer::Loading);
}

void Game::flashSetting(rust::Str key) {
	banners().flash_option(config[key], configLabels());
}

void Game::dialog(std::string const& text) {
	banners().open_dialog(TextRenderer{}, assets::bytes(text));
}

Game::~Game() {
	runtime().close_screen();
}
