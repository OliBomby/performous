#include "performous-core/src/settings.rs.h"
#include "engine.hh"

#include "audio.hh"
#include "analyzer.hh"
#include "song.hh"
#include "database.hh"
#include "configuration.hh"
#include "log.hh"
#include <iostream>
#include <list>

const double Engine::TIMESTEP = 0.01;

Engine::Engine(Audio& audio, VocalTrackPtrs vocals, Database& database):
  m_audio(audio), m_session(vocals::new_session()), m_quit(), m_database(database)
{
	auto& analyzers = m_audio.analyzers();
	if (analyzers.size() != vocals.size()) throw std::logic_error("Engine requires the same number of vocal tracks as there are analyzers.");
	// Clear old player information
	m_database.cur.clear();
	m_database.scores.clear();
	unsigned i = 0;
	for (Analyzer& a: analyzers) {
		m_database.cur.emplace_back(*vocals.at(i), a, *m_session);
		m_players.push_back(&m_database.cur.back());
		++i;
	}
	m_thread.reset(new std::thread(std::ref(*this)));
}

// Only the render thread writes to the graph, pitch history, and feedback animations.
void Engine::present() {
	m_session->receive(m_updates);
	size_t begin = 0;
	for (auto const& frame: m_updates.frames) {
		m_players.at(frame.player)->apply(frame, {m_updates.lights.data() + begin, frame.light_end - begin});
		begin = frame.light_end;
	}
}

void Engine::operator()() try {
	std::vector<vocals::Reading> readings;
	readings.reserve(m_players.size());
	while (!m_quit) {
		for (auto* player: m_players) player->m_analyzer.process();
		double t = m_audio.getPosition() - settings::round_trip();
		double delay = m_session->delay(t);
		if (delay > 0.0) { std::this_thread::sleep_for(delay * 1s); continue; }
		readings.clear();
		for (auto* player: m_players) readings.push_back(player->reading());
		m_session->record({readings.data(), readings.size()}, settings::difficulty());
	}
} catch (std::exception const& e) {
	// An exception escaping a thread function calls std::terminate: stop scoring instead of killing the game
	SpdLogger::error(LogSystem::SINGING, "Singing engine stopped, exception={}", e.what());
}
