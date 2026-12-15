#include "screen_practice.hh"

#include "audio.hh"
#include "performous-core/src/game.rs.h"
#include "fs.hh"
#include "controllers.hh"
#include "theme.hh"
#include "progressbar.hh"
#include "game.hh"

ScreenPractice::ScreenPractice(Game& game, Audio& audio):
  Screen(game), m_audio(audio)
{}

void ScreenPractice::enter() {
	m_audio.playMusic(getGame(), findFile("practice.ogg"));
	// draw vu meters
	for (size_t i = 0, mics = m_audio.inputs().count(); i < mics; ++i) {
		auto progressBarPtr = std::unique_ptr<ProgressBar>(std::make_unique<ProgressBar>(findFile("vumeter_bg.svg"), findFile("vumeter_fg.svg"), ProgressBar::Mode::VERTICAL, 0.136, 0.023));
		m_vumeters.push_back(std::move(progressBarPtr));
	}
	reloadGL();
	getGame().controllers.enableEvents(true);
}

void ScreenPractice::reloadGL() {
	theme = std::make_unique<ThemePractice>();
}

void ScreenPractice::exit() {
	getGame().controllers.enableEvents(false);
	m_vumeters.clear();
	theme.reset();
}

void ScreenPractice::manageEvent(input::Action const& event) {
	auto& game = getGame();
	try { game.runtime().practice(game.controllers.router(), m_audio.output(), event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPractice::draw() {
	auto& window = getGame().getWindow();
	theme->bg.draw(window);
	this->draw_analyzers();
}

void ScreenPractice::draw_analyzers() {
	auto& window = getGame().getWindow();
	theme->note.dimensions.fixed_height(0.03f);
	theme->sharp.dimensions.fixed_height(0.09f);
	auto const& inputs = m_audio.inputs();
	auto count = std::min(inputs.count(), m_vumeters.size());
	for (std::size_t i = 0; i < count; ++i) {
		inputs.mic(i).practice(i, m_frame);
		m_vumeters[i]->dimensions.screen_bottom(0.0f).left_at(m_frame.meter_left).fixed_width(0.04f);
		m_vumeters[i]->draw(window, m_frame.level);
		for (auto const& note: m_frame.notes) {
			theme->note.dimensions.left_at(note.x).center(note.y);
			theme->note.draw(window);
			if (note.sharp) {
				theme->sharp.dimensions.right_at(note.x).center(note.y);
				theme->sharp.draw(window);
			}
		}
	}
	if (count && m_frame.frequency > 0.0)
		theme->note_txt.draw(window, std::string(m_frame.caption()));
}
