#include "dancegraph.hh"
#include "configuration.hh"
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
DanceGraph::DanceGraph(Game &game, Audio& audio, Song const& song, input::DevicePtr dev):
  InstrumentGraph(game, audio, song, dev),
  m_level(DanceDifficulty::BEGINNER),
  m_engine(*this, song.stops),
  m_beat(findFile("dancebeat.svg")),
  m_arrows(findFile("arrows.svg")),
  m_arrows_cursor(findFile("arrows_cursor.svg")),
  m_arrows_hold(findFile("arrows_hold.svg")),
  m_mine(findFile("mine.svg"))
{
	std::vector<unsigned> levels;
	for (auto const& [name, track]: song.danceTracks) {
		levels.clear();
		for (auto const& level: track) levels.push_back(static_cast<unsigned>(level.first));
		m_tracks->add_dance(name, {levels.data(), levels.size()});
	}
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
	m_menu.select(1);
}

bool DanceGraph::selectLevel(int level) {
	auto const& modes = m_song.danceTracks.at(std::string(m_tracks->current()));
	auto it = modes.find(DanceDifficulty(level));
	if (it == modes.end()) return false;
	m_engine.setNotes(it->second.notes);
	m_view->reset_hits(m_engine.notes().size());
	m_level = it->first;
	m_recorder->chart(m_tracks->current(), static_cast<unsigned>(level));
	updateJoinMenu();
	return true;
}

/// Handles input and some logic
void DanceGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	m_recorder->frame(time);
	m_engine.settings.missPenalty = config["game/instrument_miss_penalty"].b();
	time = m_engine.beginFrame(time);
	bool difficulty_changed = false;
	// Handle all events
	for (input::Event ev; m_dev->getEvent(ev); ) {
		auto control = route(ev, time);
		applyMenu(control);
		if (control.dispatch == instrument::Dispatch::Adjust) {
			difficulty_changed = true;
			adjustSelection();
		} else if (control.dispatch == instrument::Dispatch::Play) {
			m_recorder->input(control.button, ev.value, 0.0);
			m_engine.input(time, control.panel, ev.pressed());
			m_view->light(control.panel, ev.pressed());
		}
	}

	// Countdown to start
	double const notesBegin = m_engine.getNotesBeginTime();
	handleCountdown(time, notesBegin);

	m_engine.update(time);
	if (difficulty_changed) m_player.active(); // if difficulty is changed, m_dead would get incorrect
	m_recorder->state(m_engine.score(), m_engine.streak(), m_engine.longestStreak(), 0.0);
}

void DanceGraph::onStop() {
	m_popups.push_back(Popup(_("STOP!"),  Color(1.0f, 0.8f, 0.0f), 2.0f, m_popupText.get()));
}

void DanceGraph::onBigStreak(int streak) {
	m_popups.push_back(Popup(std::to_string(unsigned(streak)) + "\n" + _("Streak!"),
	  Color(1.0f, 0.0f, 0.0f), 1.0f, m_popupText.get()));
}

void DanceGraph::onNotePassed(double time) {
	m_player.note_passed(time);
}

void DanceGraph::saveReport() {
	std::vector<recording::Chart> charts;
	for (auto const& c: m_recorder->charts()) {
		auto mode = m_song.danceTracks.find(std::string(c.track));
		if (mode == m_song.danceTracks.end()) continue;
		auto level = mode->second.find(DanceDifficulty(c.level));
		if (level == mode->second.end()) continue;
		recording::Chart chart;
		chart.steps.reserve(level->second.notes.size());
		for (auto const& n: level->second.notes)
			chart.steps.push_back({n.begin, n.end, static_cast<unsigned>(n.note), static_cast<std::uint8_t>(n.type)});
		charts.push_back(std::move(chart));
	}
	std::vector<recording::Stop> stops;
	stops.reserve(m_song.stops.size());
	for (auto const& [time, duration]: m_song.stops) stops.push_back({time, duration});
	recording::Options options{};
	options.instrument = recording::Instrument::Dance;
	options.settings.missPenalty = config["game/instrument_miss_penalty"].b();
	writeReport(*m_recorder, m_song.filename, options, charts, stops);
}

void DanceGraph::drawArrow(int panel, Texture& tex, bool hold) {
	glActiveTexture(GL_TEXTURE0);
	glBindTexture(tex.type(), tex.id());
	auto icon = dance::icon(panel, hold);
	glutil::VertexArray::drawVertices(GL_TRIANGLE_STRIP, icon.vertices.data(), 4);
}

/// Draws the dance graph
void DanceGraph::draw(double time) {
	time = m_engine.core().chart_time(time);

	auto& window = m_game.getWindow();
	Dimensions dimensions(1.0f); // FIXME: bogus aspect ratio (is this fixable?)
	dimensions.screenTop().middle(static_cast<float>(m_cx.get())).stretch(static_cast<float>(m_width.get()), 1.0f);
	ViewTrans view(window, 0.5f * (dimensions.x1() + dimensions.x2()), 0.0f, 0.75f);  // Apply a per-player local perspective
	{
		using namespace glmath;
		// Some matrix magic to get the viewport right
		float temp_s = dimensions.w() / 8.0f; // Allow for 8 pads to fit on a track
		Transform trans(window, translate(vec3(0.0f, dimensions.y1(), 0.0f)) * scale(temp_s));

		// Draw the "neck" graph (beat lines)
		drawBeats(time);

		// Arrows on cursor
		{
			UseShader us(getShader(window, "dancenote"));
			m_uniforms.clock = static_cast<float>(time);
			m_uniforms.noteType = 0;
			m_uniforms.scale = m_layout.scale;
			for (unsigned arrow_i = 0; arrow_i < m_pads; ++arrow_i) {
				m_uniforms.hitAnim = m_view->brightness(arrow_i);
				m_uniforms.position = glmath::vec2(m_layout.x[arrow_i], m_layout.cursor);
				glBufferSubData(GL_UNIFORM_BUFFER, m_uniforms.offset(), m_uniforms.size(), &m_uniforms);
				drawArrow(static_cast<int>(arrow_i), m_arrows_cursor);
			}
		}

		m_engine.core().arrows(time, m_layout, m_visible);
		auto notes = m_engine.notes();
		for (auto const& arrow: m_visible) drawNote(notes[arrow.index], arrow, time);
	}
	drawInfo(time, dimensions); // Go draw some texts and other interface stuff
}

void DanceGraph::drawBeats(double time) {
	auto& window = m_game.getWindow();
	UseTexture tex(window, m_beat);
	dance::beat_strip(time, {m_song.beats.data(), m_song.beats.size()}, m_layout, m_beats);
	glutil::VertexArray::drawVertices(GL_TRIANGLE_STRIP, m_beats.data(), static_cast<GLsizei>(m_beats.size()));
}

void DanceGraph::drawNote(dance::Step const& note, dance::Arrow const& arrow, double time) {
	auto& window = m_game.getWindow();
	auto feedback = m_view->feedback(note, arrow, m_layout.scale);
	auto panel = static_cast<int>(note.panel);
	{
		UseShader us(getShader(window, "dancenote"));
		m_uniforms.hitAnim = feedback.glow;
		m_uniforms.clock = static_cast<float>(time);
		m_uniforms.scale = m_layout.scale;
		m_uniforms.noteType = arrow.kind;
		m_uniforms.position = glmath::vec2(arrow.x, arrow.y);
		glBufferSubData(GL_UNIFORM_BUFFER, m_uniforms.offset(), m_uniforms.size(), &m_uniforms);
		if (arrow.kind == 2) {
			drawArrow(panel, m_arrows_hold, true);
			if (arrow.length > 0) {
				auto tail = dance::tail(panel, arrow);
				glutil::VertexArray::drawVertices(GL_TRIANGLE_STRIP, tail.vertices.data(), 6);
			}
		} else {
			drawArrow(note.mine ? -1 : panel, note.mine ? m_mine : m_arrows);
		}
	}
	if (!feedback.label.empty()) {
		Transform trans(window, glmath::translate(glmath::vec3(0.0f, 0.0f, feedback.depth)));
		ColorTrans color(window, Color::alpha(feedback.alpha));
		auto text = std::string(feedback.label);
		if (note.score && !arrow.holding) text = _(text);
		m_popupText->render(_(text));
		m_popupText->dimensions().middle(arrow.x).center(m_layout.cursor).stretch(feedback.width, feedback.height);
		m_popupText->draw(window);
	}
}

/// Draw popups and other info texts
void DanceGraph::drawInfo(double /*time*/, Dimensions dimensions) {
	if (!menuOpen()) {
		auto& window = m_game.getWindow();
		// Draw scores
		m_text.dimensions.screenBottom(-0.35f).middle(0.32f * dimensions.w());
		m_text.draw(window, std::to_string(unsigned(getScore())));
		m_text.dimensions.screenBottom(-0.32f).middle(0.32f * dimensions.w());
		m_text.draw(window, std::to_string(unsigned(m_engine.streak())) + "/"
		  + std::to_string(unsigned(m_engine.longestStreak())));
	}
	drawPopups();
}
