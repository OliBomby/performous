#include "danceengine.hh"
#include <algorithm>

double DanceEngine::points(double error) { return dance::points(error); }

DanceEngine::DanceEngine(Listener& listener, charts::DanceTracks const& charts):
  m_listener(listener), m_core(dance::player(charts)) {}

void DanceEngine::setNotes(charts::Steps const& notes) {
	auto steps = dance::playable(notes);
	// Preserve the host standard library's order for simultaneous steps.
	std::sort(steps.begin(), steps.end(), [](auto const& a, auto const& b) { return a.end < b.end; });
	m_core->set_steps(std::move(steps));
}

void DanceEngine::resetScore() { m_core->reset_score(); }

double DanceEngine::beginFrame(double time) {
	auto frame = m_core->begin_frame(time);
	if (frame.stopped) m_listener.onStop();
	for (size_t i = 0; i < frame.passed; ++i) m_listener.onNotePassed(frame.time);
	return frame.time;
}

void DanceEngine::input(double time, unsigned panel, bool pressed) {
	m_core->input(time, panel, pressed, settings.missPenalty);
}

void DanceEngine::update(double time) {
	int streak = m_core->update(time, settings.missPenalty);
	if (streak) m_listener.onBigStreak(streak);
}
