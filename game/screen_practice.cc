#include "screen_practice.hh"

#include "audio.hh"
#include "performous-core/src/game.rs.h"
#include "fs.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "game.hh"

ScreenPractice::ScreenPractice(Game& game, devices::Session& audio):
  Screen(game), m_audio(audio)
{}

void ScreenPractice::enter() {
	playTheme(m_audio, findFile("practice.ogg"), false);
	m_panel->start(m_audio.inputs(), TextRenderer{}, getGame().controllers->router());
}

void ScreenPractice::reloadGL() {
	m_panel->reload(TextRenderer{});
}

void ScreenPractice::exit() {
	m_panel->leave(getGame().controllers->router());
}

void ScreenPractice::manageEvent(input::Action const& event) {
	auto& game = getGame();
	try { game.runtime().practice(game.controllers->router(), m_audio.output(), event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPractice::draw() {
	m_panel->draw(m_audio.inputs(), getGame().getWindow(), TextRenderer{});
}
