#include "dancegraph.hh"
#include "configuration.hh"
#include "dancesteps.hh"
#include "song.hh"
#include "i18n.hh"
#include "graphic/view_trans.hh"

#include <stdexcept>
#include <algorithm>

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
DanceGraph::DanceGraph(Game &game, Audio& audio, Song const& song, input::Claim dev):
  InstrumentGraph(game, audio, song, std::move(dev)),
  m_session(dance::session(song.chart.dance)),
  m_beat(findFile("dancebeat.svg")),
  m_arrows(findFile("arrows.svg")),
  m_arrows_cursor(findFile("arrows_cursor.svg")),
  m_arrows_hold(findFile("arrows_hold.svg")),
  m_mine(findFile("mine.svg"))
{
	m_tracks->add_dance(song.chart.dance);
	if (!m_tracks->start(0)) throw std::runtime_error("Could not find any dance tracks.");
	finalizeTrackChange();
	setupJoinMenu();
}

void DanceGraph::finalizeTrackChange() {
	m_layout = dance::layout(m_tracks->current());
	m_pads = m_layout.panels;
	if (m_pads == 0) throw std::runtime_error("Unknown track " + std::string(m_tracks->current()));
	changeDifficulty(0);
	setupJoinMenu();
	m_menu.nav.select(1, m_menu.rows.size());
}

bool DanceGraph::selectLevel(int level) {
	auto const& dance = m_song.chart.dance;
	auto index = dance.find_steps(m_tracks->current(), static_cast<unsigned>(level));
	if (index == dance.tracks.size()) return false;
	m_session->select_steps(m_tracks->current(), static_cast<unsigned>(level), dance::ordered_steps(dance.tracks[index]));
	updateJoinMenu();
	return true;
}

/// Handles input and some logic
void DanceGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	auto frame = m_session->start_frame(time, config["game/instrument_miss_penalty"].b(), m_player);
	if (frame.stopped) onStop();
	time = frame.time;
	bool difficulty_changed = false;
	// Handle all events
	for (input::InputEvent ev{}; m_dev.events->pop(ev); ) {
		auto control = route(ev, time);
		applyMenu(control);
		if (control.dispatch == instrument::Dispatch::Adjust) {
			difficulty_changed = true;
			adjustSelection();
		} else if (control.dispatch == instrument::Dispatch::Play) {
			m_session->press(control.button, control.panel, ev.value);
		}
	}

	handleCountdown(time, m_session->notes_begin());
	if (int streak = m_session->end_frame(difficulty_changed, m_player)) onBigStreak(streak);
}

void DanceGraph::onStop() {
	m_popups.push_back(Popup(_("STOP!"),  Color(1.0f, 0.8f, 0.0f), 2.0f, m_popupText.get()));
}

void DanceGraph::onBigStreak(int streak) {
	m_popups.push_back(Popup(std::to_string(unsigned(streak)) + "\n" + _("Streak!"),
	  Color(1.0f, 0.0f, 0.0f), 1.0f, m_popupText.get()));
}

void DanceGraph::saveReport() {
	recording::Options options{};
	options.instrument = recording::Instrument::Dance;
	options.settings.missPenalty = config["game/instrument_miss_penalty"].b();
	writeReport(m_session->report(), m_song.filename, options);
}

void DanceGraph::drawArrow(dance::Sprite const& sprite, Texture& texture) {
	glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().dance, sizeof(sprite.block), &sprite.block);
	glActiveTexture(GL_TEXTURE0);
	glBindTexture(texture.type(), texture.id());
	glutil::drawVertices(GL_TRIANGLE_STRIP, sprite.icon.vertices.data(), 4);
}

void DanceGraph::draw(double time) {
	auto const& beats = m_song.chart.timeline.beats;
	m_session->draw(time, m_layout, {beats.data(), beats.size()}, m_scene);
	auto& window = m_game.getWindow();
	Dimensions dimensions(1.0f); // FIXME: bogus aspect ratio (is this fixable?)
	dimensions.screenTop().middle(static_cast<float>(m_cx.get())).stretch(static_cast<float>(m_width.get()), 1.0f);
	ViewTrans view(window, 0.5f * (dimensions.x1() + dimensions.x2()), 0.0f, 0.75f);  // Apply a per-player local perspective
	{
		// Some matrix magic to get the viewport right
		float temp_s = dimensions.w() / 8.0f; // Allow for 8 pads to fit on a track
		Transform trans(window, display::positioned(0.0f, dimensions.y1(), 0.0f, temp_s));

		{
			UseTexture tex(window, m_beat);
			glutil::drawVertices(GL_TRIANGLE_STRIP, m_scene.beats.data(), static_cast<GLsizei>(m_scene.beats.size()));
		}
		{
			UseShader us(getShader(window, "dancenote"));
			for (auto const& cursor: m_scene.cursors) drawArrow(cursor, m_arrows_cursor);
		}
		for (auto const& note: m_scene.notes) drawNote(note);
	}
	drawInfo(dimensions);
}

void DanceGraph::drawNote(dance::RenderedArrow const& note) {
	auto& window = m_game.getWindow();
	auto const& block = note.sprite.block;
	{
		UseShader us(getShader(window, "dancenote"));
		drawArrow(note.sprite, block.kind == 2 ? m_arrows_hold : block.kind == 3 ? m_mine : m_arrows);
		if (note.has_tail) {
			auto const& tail = m_scene.tails.at(note.tail_index);
			glutil::drawVertices(GL_TRIANGLE_STRIP, tail.vertices.data(), 6);
		}
	}
	auto const& feedback = note.feedback;
	if (!feedback.label.empty()) {
		Transform trans(window, display::translation(0.0f, 0.0f, feedback.depth));
		ColorTrans color(window, Color::alpha(feedback.alpha));
		auto text = std::string(feedback.label);
		if (note.translate_rank) text = _(text);
		m_popupText->render(_(text));
		m_popupText->dimensions().middle(block.position[0]).center(m_layout.cursor).stretch(feedback.width, feedback.height);
		m_popupText->draw(window);
	}
}

/// Draw popups and other info texts
void DanceGraph::drawInfo(Dimensions dimensions) {
	if (!menuOpen()) {
		auto& window = m_game.getWindow();
		// Draw scores
		m_text.dimensions.screenBottom(-0.35f).middle(0.32f * dimensions.w());
		m_text.draw(window, std::to_string(unsigned(getScore())));
		m_text.dimensions.screenBottom(-0.32f).middle(0.32f * dimensions.w());
		auto const& score = m_session->game().score();
		m_text.draw(window, std::to_string(unsigned(score.streak)) + "/" + std::to_string(unsigned(score.longest)));
	}
	drawPopups();
}
