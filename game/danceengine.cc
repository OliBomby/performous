#include "danceengine.hh"
#include <algorithm>

namespace {
	rust::Vec<dance::Stop> chartStops(DanceEngine::Stops const& stops) {
		rust::Vec<dance::Stop> out;
		out.reserve(stops.size());
		for (auto const& [time, duration]: stops) out.push_back({time, duration});
		return out;
	}
}

double DanceEngine::points(double error) { return dance::points(error); }

DanceEngine::DanceEngine(Listener& listener, Stops const& stops):
  m_listener(listener), m_core(dance::new_dance(chartStops(stops))) {}

void DanceEngine::setNotes(Notes const& notes) {
	rust::Vec<dance::Step> steps;
	steps.reserve(notes.size());
	for (auto const& note: notes) {
		if (!(note.note >= 0 && note.note < max_panels && std::isfinite(note.begin) && std::isfinite(note.end))) continue;
		steps.push_back({note.begin, note.end, static_cast<unsigned>(note.note), note.type == Note::Type::MINE,
		                 false, false, 0.0, getNaN(), 0});
	}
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
