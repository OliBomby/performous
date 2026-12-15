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
DanceGraph::DanceGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev):
  InstrumentGraph(game, audio, song, std::move(dev)),
  m_session(dance::session(song.dance)),
  m_beat(findFile("dancebeat.svg")),
  m_arrows(findFile("arrows.svg")),
  m_arrows_cursor(findFile("arrows_cursor.svg")),
  m_arrows_hold(findFile("arrows_hold.svg")),
  m_mine(findFile("mine.svg"))
{
	m_tracks->add_dance(song.dance);
	if (!m_tracks->start(0)) throw std::runtime_error("Could not find any dance tracks.");
	finalizeTrackChange();
	setupJoinMenu();
}

void DanceGraph::finalizeTrackChange() {
	m_layout = dance::layout(m_tracks->current());
	if (m_layout.panels == 0) throw std::runtime_error("Unknown track " + std::string(m_tracks->current()));
	changeDifficulty(0);
	setupJoinMenu();
	m_menu.nav.select(1, m_menu.rows.size());
}

bool DanceGraph::selectLevel(int level) {
	auto const& dance = m_song.dance;
	auto index = dance.find_steps(m_tracks->current(), static_cast<unsigned>(level));
	if (index == dance.tracks.size()) return false;
	m_session->select_steps(m_tracks->current(), static_cast<unsigned>(level), dance::ordered_steps(dance.tracks[index]));
	updateJoinMenu();
	return true;
}

/// Handles input and some logic
void DanceGraph::engine() {
	double time = m_audio.output().position();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	auto frame = m_session->start_frame(time, config["game/instrument_miss_penalty"].b(), m_player);
	if (frame.stopped) onStop();
	time = frame.time;
	bool difficulty_changed = false;
	for (;;) {
		auto batch = m_session->events(m_dev, m_player, m_menu, *m_tracks);
		if (batch.end != instrument::BatchEnd::Adjust) break;
		batch.deliver(*this);
		difficulty_changed = true;
	}

	handleCountdown(time, m_session->notes_begin());
	if (int streak = m_session->end_frame(difficulty_changed, m_player)) onBigStreak(streak);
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

void DanceGraph::drawArrow(dance::Sprite const& sprite, Texture& texture) {
	glBufferSubData(GL_UNIFORM_BUFFER, glutil::uniforms().dance, sizeof(sprite.block), &sprite.block);
	glActiveTexture(GL_TEXTURE0);
	glBindTexture(texture.type(), texture.id());
	glutil::drawVertices(GL_TRIANGLE_STRIP, sprite.icon.vertices.data(), 4);
}

struct DanceGraph::Painter final: dance::TrackPainter {
	DanceGraph& graph;
	Window& window;
	Painter(DanceGraph& g, Window& w): graph(g), window(w) {}
	void beats(Vertices vertices) override {
		UseTexture tex(window, graph.m_beat);
		glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}
	void cursors(rust::Slice<dance::Sprite const> sprites) override {
		UseShader us(window.programs().dance);
		for (auto const& sprite: sprites) graph.drawArrow(sprite, graph.m_arrows_cursor);
	}
	void arrow(dance::Sprite const& sprite, dance::ArrowSkin skin, Vertices tail) override {
		UseShader us(window.programs().dance);
		using dance::ArrowSkin;
		auto& texture = skin == ArrowSkin::Hold ? graph.m_arrows_hold : skin == ArrowSkin::Mine ? graph.m_mine : graph.m_arrows;
		graph.drawArrow(sprite, texture);
		if (!tail.empty()) glutil::drawVertices(GL_TRIANGLE_STRIP, tail.data(), static_cast<GLsizei>(tail.size()));
	}
	void rank(dance::Feedback const& feedback, float x, float y, bool translate) override {
		Transform trans(window, display::translation(0.0f, 0.0f, feedback.depth));
		ColorTrans color(window, Color::alpha(feedback.alpha));
		auto text = std::string(feedback.label);
		if (translate) text = _(text);
		auto& popup = **graph.m_popupText;
		popup.prepare_string(TextRenderer{}, _(text));
		popup.area().centered(x, y).stretch(feedback.width, feedback.height);
		popup.draw_simple(window);
	}
};

void DanceGraph::draw(double time) {
	auto const& beats = m_song.timeline.beats;
	auto area = m_session->prepare_track(time, m_layout, {beats.data(), beats.size()}, *m_overlay, virtH());
	auto& window = m_game.getWindow();
	ViewTrans view(window, area.center, 0.0f, 0.75f);
	{
		Transform trans(window, area.transform);
		Painter painter(*this, window);
		m_session->paint_track(painter);
	}
	drawInfo(area.width);
}

/// Draw popups and other info texts
void DanceGraph::drawInfo(float width) {
	if (!menuOpen()) {
		auto& window = m_game.getWindow();
		for (auto const& row: m_session->counters(width)) {
			m_text.dimensions.screen_bottom(row.bottom).middle(row.x);
			m_text.draw_bytes(TextRenderer{}, window, {row.text.data(), row.text.size()});
		}
	}
	drawPopups();
}
