#include "guitarengine.hh"
#include "log.hh"

unsigned GuitarEngine::basePitch(Difficulty level) {
	return instrument::base_pitch(static_cast<unsigned>(level));
}

bool GuitarEngine::hasDifficulty(instrument::Part const& track, Difficulty level) {
	return track.supports(static_cast<unsigned>(level));
}

GuitarEngine::GuitarEngine(Listener& listener, bool drums, bool proMode, bool songHasBRE):
  m_listener(listener), m_drums(drums), m_proMode(proMode),
  m_core(instrument::new_guitar(drums, proMode, songHasBRE)) {}

bool GuitarEngine::setDifficulty(instrument::Part const& track, Difficulty level) {
	if (!hasDifficulty(track, level)) return false;
	bool ok = m_core->select({track.frets.data(), track.frets.size()}, static_cast<unsigned>(level));
	m_animation.clear();
	std::array<AnimValue, 5> row;
	row.fill(AnimValue(0.0, 1.5));
	m_animation.resize(chords().size(), row);
	return ok;
}

void GuitarEngine::resetScore() { m_core->reset_score(); }
void GuitarEngine::beginFrame(double time) { m_core->begin_frame(time); }

void GuitarEngine::input(double time, input::InputEvent const& ev) {
	// Drums have no held frets. Only strikes can change the engine state.
	if (m_drums && ev.value == 0.0) return;
	auto noise = !m_drums && ev.button == to_underlying(input::ButtonId::GUITAR_WHAMMY) ? whammyNoise() : 0.0;
	auto layer = ev.button >> 8;
	auto fret = ev.button & 0xff;
	if (m_drums && layer < 8 && fret < 5)
		SpdLogger::debug(LogSystem::INSTRUMENTS, "DrumHit={}, Layer={}, Fret={}.", time, layer, fret);
	notify(m_core->input(time, ev.button, ev.value, noise, settings));
}

void GuitarEngine::update(double time) {
	notify(m_core->update(time, settings));
}

void GuitarEngine::notify(rust::Slice<instrument::Notification const> effects) {
	using Effect = instrument::Effect;
	for (auto const& e: effects) {
		switch (e.effect) {
			case Effect::Miss: m_listener.onMiss(static_cast<int>(e.value)); break;
			case Effect::Flame: m_listener.onFlame(static_cast<unsigned>(e.value)); break;
			case Effect::Kick: m_listener.onDrumKick(); break;
			case Effect::ErrorMeter: m_listener.onErrorMeter(e.value); break;
			case Effect::Power: m_listener.onStarpowerActivated(); break;
			case Effect::SoloEnded: m_listener.onSoloEnded(static_cast<unsigned>(e.value)); break;
			case Effect::Streak: m_listener.onBigStreak(static_cast<int>(e.value)); break;
			case Effect::Passed: m_listener.onChordPassed(e.value); break;
		}
	}
}
