#include "player.hh"

#include "analyzer.hh"
#include "microphones.hh"

Player::Player(VocalTrack& vocal, Analyzer& analyzer, vocals::Session& session):
  m_vocal(vocal), m_analyzer(analyzer), m_color(getMicrophoneColor(analyzer.getId())),
  m_score(), m_prevLineScore(-1.0), m_feedbackFader(0.0, 2.0), m_activitytimer() {
	rust::Vec<vocals::Note> notes;
	notes.reserve(vocal.notes.size());
	for (auto const& n: vocal.notes) {
		n.power = 0.0f;
		notes.push_back({n.begin, n.end, n.note, static_cast<std::uint8_t>(n.type)});
	}
	session.add(std::move(notes), vocal.m_scoreFactor, vocal.endTime);
}

vocals::Reading Player::reading() const {
	return m_analyzer.reading(m_vocal.tuning);
}

void Player::apply(vocals::Frame const& frame, rust::Slice<vocals::Light const> lights) {
	m_pitch.push_back({frame.frequency, frame.db});
	auto const& state = frame.feedback;
	m_activitytimer = state.activity;
	m_score = state.score;
	m_prevLineScore = state.previous_line;
	if (state.flash) m_feedbackFader.setValue(1.0);
	for (auto const& light: lights) {
		auto& note = m_vocal.notes.at(light.index);
		note.power = light.finished ? 0.0f : std::max(note.power * light.fade, light.power);
		if (light.star) note.stars.push_back(m_color);
	}
}
