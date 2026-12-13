#include "guitarengine.hh"
#include "log.hh"

unsigned GuitarEngine::basePitch(Difficulty level) {
	return instrument::base_pitch(static_cast<unsigned>(level));
}

char const* GuitarEngine::difficultyName(Difficulty level) {
	static constexpr char const* names[] = {"Kids", "Easy", "Medium", "Hard", "Expert"};
	return level >= Difficulty::KIDS && level < Difficulty::COUNT ? names[to_underlying(level)] : "";
}

bool GuitarEngine::hasDifficulty(InstrumentTrack const& track, Difficulty level) {
	auto base = basePitch(level);
	auto it = track.nm.lower_bound(base);
	return base && it != track.nm.end() && it->first < base + 5;
}

GuitarEngine::GuitarEngine(Listener& listener, bool drums, bool proMode, bool songHasBRE):
  m_listener(listener), m_drums(drums), m_proMode(proMode),
  m_core(instrument::new_guitar(drums, proMode, songHasBRE)) {}

bool GuitarEngine::setDifficulty(InstrumentTrack const& track, Difficulty level) {
	if (!hasDifficulty(track, level)) return false;
	rust::Vec<instrument::Lane> lanes;
	lanes.reserve(track.nm.size());
	for (auto const& [pitch, notes]: track.nm) {
		instrument::Lane lane;
		lane.pitch = pitch;
		lane.notes.reserve(notes.size());
		for (auto const& n: notes) lane.notes.push_back({n.begin, n.end});
		lanes.push_back(std::move(lane));
	}
	bool ok = m_core->select(std::move(lanes), static_cast<unsigned>(level));
	m_animation.clear();
	std::array<AnimValue, 5> row;
	row.fill(AnimValue(0.0, 1.5));
	m_animation.resize(chords().size(), row);
	return ok;
}

void GuitarEngine::resetScore() { m_core->reset_score(); }
void GuitarEngine::beginFrame(double time) { m_core->begin_frame(time); }

void GuitarEngine::input(double time, input::Event ev) {
	auto noise = !m_drums && ev.button == input::ButtonId::GUITAR_WHAMMY ? whammyNoise() : 0.0;
	if (m_drums && ev.pressed() && ev.button.layer() < 8 && ev.button.num() < 5)
		SpdLogger::debug(LogSystem::INSTRUMENTS, "DrumHit={}, Layer={}, Fret={}.", time, ev.button.layer(), ev.button.num());
	notify(m_core->input(time, to_underlying(ev.button.id), ev.value, noise, settings.missPenalty,
	                     settings.missVolumePercent[m_core->state().level]));
}

void GuitarEngine::update(double time) {
	notify(m_core->update(time, settings.missVolumePercent[m_core->state().level]));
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
