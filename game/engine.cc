#include "engine.hh"

#include "audio.hh"
#include "analyzer.hh"
#include "song.hh"
#include "database.hh"
#include "log.hh"
#include <stdexcept>

Engine::Engine(Audio& audio, VocalTrackPtrs vocals, Database& database):
  m_session(vocals::new_session()), m_worker(microphone::worker())
{
	auto& analyzers = audio.analyzers();
	if (analyzers.size() != vocals.size()) throw std::logic_error("Engine requires the same number of vocal tracks as there are analyzers.");
	// Clear old player information
	database.cur.clear();
	database.scores.clear();
	unsigned i = 0;
	for (Analyzer& a: analyzers) {
		auto& vocal = *vocals.at(i);
		m_worker->listen(a.microphone(), vocal.tuning);
		database.cur.emplace_back(vocal, a.getId(), *m_session);
		m_players.push_back(&database.cur.back());
		++i;
	}
	m_worker->start(*m_session, audio.output());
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

void Engine::kill() {
	if (!m_worker->stop()) SpdLogger::error(LogSystem::SINGING, "Singing engine stopped unexpectedly");
}
