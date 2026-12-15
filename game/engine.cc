#include "engine.hh"

#include "audio.hh"
#include "song.hh"
#include "database.hh"
#include "log.hh"
#include "microphones.hh"
#include <stdexcept>

Engine::Engine(Audio& audio, charts::VocalParts& vocals, rust::Slice<std::uint16_t const> selected, Database& database):
  m_session(vocals::new_session()), m_vocals(vocals), m_players(*database.cur), m_worker(microphone::worker())
{
	auto const& inputs = audio.inputs();
	if (inputs.count() != selected.size()) throw std::logic_error("Engine requires the same number of vocal tracks as there are analyzers.");
	// Clear old player information
	m_players.clear();
	database.scores->clear();
	for (std::size_t i = 0; i < inputs.count(); ++i) {
		auto color = getMicrophoneColor(std::string(inputs.name(i)));
		double tuning = m_players.join(*m_session, m_vocals, selected[i], {color.r, color.g, color.b, color.a});
		m_worker->listen(inputs.mic(i), tuning);
	}
	m_worker->start(*m_session, audio.output());
}

// Only the render thread writes to the graph, pitch history, and feedback animations.
void Engine::present() {
	m_players.present(*m_session, m_vocals);
}

void Engine::kill() {
	if (!m_worker->stop()) SpdLogger::error(LogSystem::SINGING, "Singing engine stopped unexpectedly");
}
