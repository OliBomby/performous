#include "dancegraph.hh"
#include "configuration.hh"
#include "song.hh"
#include "i18n.hh"

#include <stdexcept>

namespace {
	#if 0 // Here is some dummy gettext calls to populate the dictionary
	_("Beginner") _("Easy") _("Medium") _("Hard") _("Challenge")
	#endif

	#if 0 // Translation keys selected by the Rust dance renderer.
	_("Perfect!") _("Excellent!-") _("Great!-") _(" Good!- ") _("  OK!-  ") _("Late!-")
	_("-Excellent!") _("-Great!") _(" -Good! ") _("  -OK!  ") _("-Early!") _("Way off!")
	#endif

}


/// Constructor
DanceGraph::DanceGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev) try:
  InstrumentGraph(game, audio, song, std::move(dev)),
  m_session(dance::session(song.dance)),
  m_lane(dance::lane(TextRenderer{}, song.dance, *m_tracks))
{
	finalizeTrackChange();
	setupJoinMenu();
} catch (rust::Error const& error) {
	throw std::runtime_error(error.what());
}

void DanceGraph::finalizeTrackChange() {
	try { m_lane->set_mode(m_tracks->current()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	changeDifficulty(0);
	setupJoinMenu();
	m_menu.nav.select(1, m_menu.rows.size());
}

bool DanceGraph::selectLevel(int level) {
	if (!m_session->select_level(m_song.dance, m_tracks->current(), level)) return false;
	updateJoinMenu();
	return true;
}

/// Handles input and some logic
void DanceGraph::engine() {
	double time = m_audio.output().position();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	auto frame = m_session->start_frame(time, config["game/instrument_miss_penalty"].b(), m_ui.player);
	if (frame.stopped) onStop();
	time = frame.time;
	bool difficulty_changed = false;
	for (;;) {
		auto batch = m_session->events(m_dev, m_ui.player, m_menu, *m_tracks);
		if (batch.end != instrument::BatchEnd::Adjust) break;
		batch.deliver(*this);
		difficulty_changed = true;
	}

	handleCountdown(time, m_session->notes_begin());
	if (int streak = m_session->end_frame(difficulty_changed, m_ui.player)) onBigStreak(streak);
}

void DanceGraph::onStop() {
	m_overlay->stopped(_("STOP!"));
}

void DanceGraph::saveReport() {
	recording::Options options{};
	options.instrument = recording::Instrument::Dance;
	options.settings.missPenalty = config["game/instrument_miss_penalty"].b();
	writeReport(m_session->report(), songFilename(m_song), options);
}

void DanceGraph::draw(double time) {
	auto const& beats = m_song.timeline.beats;
	m_lane->draw(TextRenderer{}, m_game.getWindow(), *m_session, *m_ui.art, *m_overlay,
		{time, {beats.data(), beats.size()}, menuOpen()});
}
