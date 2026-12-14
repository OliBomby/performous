#include "player.hh"

#include "microphones.hh"

Player::Player(VocalTrack& vocal, std::string const& mic, vocals::Session& session):
  m_vocal(vocal), m_color(getMicrophoneColor(mic)),
  m_score(), m_prevLineScore(-1.0), m_feedbackFader(0.0, 2.0), m_activitytimer() {
	vocal.highlights.reset_power(vocal.line.notes.size());
	session.add_voice({vocal.line.notes.data(), vocal.line.notes.size()}, vocal.m_scoreFactor, vocal.endTime);
}

void Player::apply(vocals::Frame const& frame, rust::Slice<vocals::Light const> lights) {
	m_pitch.push_back({frame.frequency, frame.db});
	auto const& state = frame.feedback;
	m_activitytimer = state.activity;
	m_score = state.score;
	m_prevLineScore = state.previous_line;
	if (state.flash) m_feedbackFader.setValue(1.0);
	m_vocal.highlights.apply(lights, {m_color.r, m_color.g, m_color.b, m_color.a});
}
