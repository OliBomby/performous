#include "screen_practice.hh"

#include "audio.hh"
#include "performous-core/src/game.rs.h"
#include "performous-core/src/menu.rs.h"
#include "fs.hh"
#include "controllers.hh"
#include "theme.hh"
#include "progressbar.hh"
#include "game.hh"
#include "analyzer.hh"

ScreenPractice::ScreenPractice(Game &game, std::string const& name, Audio& audio):
  Screen(game, name), m_audio(audio)
{}

void ScreenPractice::enter() {
	m_audio.playMusic(getGame(), findFile("practice.ogg"));
	// draw vu meters
	for (size_t i = 0, mics = m_audio.analyzers().size(); i < mics; ++i) {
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

void ScreenPractice::manageEvent(input::NavEvent const& event) {
	auto action = menus::practice_action(event.button);
	if (action == menus::Action::ReturnHome) getGame().activateScreen("Intro");
	else if (action == menus::Action::Pause) m_audio.togglePause();
	if (auto dev = getGame().controllers.registerDevice(event.source)) {
		for (input::Event ev; dev->getEvent(ev);) {
			auto sample = desktop::practice_sample(dev->type, to_underlying(ev.button.id), ev.value);
			if (!sample.empty()) m_audio.playSample(std::string(sample));
		}
	}
}

void ScreenPractice::draw() {
	auto& window = getGame().getWindow();
	theme->bg.draw(window);
	this->draw_analyzers();
}

void ScreenPractice::draw_analyzers() {
	auto& window = getGame().getWindow();
	theme->note.dimensions.fixedHeight(0.03f);
	theme->sharp.dimensions.fixedHeight(0.09f);
	auto& analyzers = m_audio.analyzers();
	auto count = std::min(analyzers.size(), m_vumeters.size());
	for (std::size_t i = 0; i < count; ++i) {
		analyzers[i].practice(i, m_frame);
		m_vumeters[i]->dimensions.screenBottom().left(m_frame.meter_left).fixedWidth(0.04f);
		m_vumeters[i]->draw(window, m_frame.level);
		for (auto const& note: m_frame.notes) {
			theme->note.dimensions.left(note.x).center(note.y);
			theme->note.draw(window);
			if (note.sharp) {
				theme->sharp.dimensions.right(note.x).center(note.y);
				theme->sharp.draw(window);
			}
		}
	}
	if (count && m_frame.frequency > 0.0)
		theme->note_txt.draw(window, std::string(m_frame.caption()));
}
