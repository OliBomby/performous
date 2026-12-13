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
	m_notes.clear();
	m_notes.reserve(notes.size());
	for (auto const& n: notes) {
		if (n.note >= 0 && n.note < max_panels && std::isfinite(n.begin) && std::isfinite(n.end))
			m_notes.emplace_back(n);
	}
	// Preserve the renderer's platform-specific tie order for simultaneous steps.
	std::sort(m_notes.begin(), m_notes.end(), [](auto const& a, auto const& b) { return a.note.end < b.note.end; });
	rust::Vec<dance::Step> steps;
	steps.reserve(m_notes.size());
	for (auto const& n: m_notes) {
		auto const& note = n.note;
		steps.push_back({note.begin, note.end, static_cast<unsigned>(note.note), note.type == Note::Type::MINE,
		                 false, false, 0.0, getNaN(), 0});
	}
	m_core->set_steps(std::move(steps));
}

// The renderer owns hit animations. Only transfer steps changed by this operation.
void DanceEngine::syncNotes() {
	auto changed = m_core->changes();
	if (changed.empty()) return;
	auto steps = m_core->steps();
	for (auto i: changed) {
		auto const& step = steps[i];
		auto& note = m_notes[i];
		note.isHit = step.hit;
		note.score = step.score;
		note.error = step.error;
		if (step.released) note.releaseTime = step.release_time;
	}
}

void DanceEngine::resetScore() { m_core->reset_score(); }

double DanceEngine::beginFrame(double time) {
	auto frame = m_core->begin_frame(time);
	if (frame.stopped) m_listener.onStop();
	syncNotes();
	for (size_t i = 0; i < frame.passed; ++i) m_listener.onNotePassed(frame.time);
	return frame.time;
}

void DanceEngine::input(double time, unsigned panel, bool pressed) {
	m_core->input(time, panel, pressed, settings.missPenalty);
	syncNotes();
}

void DanceEngine::update(double time) {
	int streak = m_core->update(time, settings.missPenalty);
	syncNotes();
	if (streak) m_listener.onBigStreak(streak);
}
