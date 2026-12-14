#include "guitargraph.hh"

#include "configuration.hh"
#include "fs.hh"
#include "assets.hh"
#include "log.hh"
#include "song.hh"
#include "i18n.hh"
#include "graphic/view_trans.hh"

#include <cmath>
#include <cstdlib>
#include <stdexcept>
#include <fmt/format.h>

namespace {
	#if 0 // Here is some dummy gettext calls to populate the dictionary
	_("Kids") _("Easy") _("Medium") _("Hard") _("Expert")
	#endif
	const float g_angle = 1.4f; // How many radians to rotate the fretboards

	Color toColor(instrument::Tint tint) {
		auto const& c = tint.channels;
		return Color(c[0], c[1], c[2], c[3]);
	}

	void drawStrip(rust::Vec<textures::Vertex> const& vertices) {
		glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}

	void drawQuads(rust::Vec<textures::Vertex> const& vertices) {
		for (std::size_t i = 0; i + 4 <= vertices.size(); i += 4)
			glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data() + i, 4);
	}
}

GuitarGraph::GuitarGraph(Game &game, Audio& audio, Song const& song, input::Claim dev, int number):
  InstrumentGraph(game, audio, song, std::move(dev)),
  m_tail(findFile("tail.svg")),
  m_tail_glow(findFile("tail_glow.svg")),
  m_tail_drumfill(findFile("tail_drumfill.svg")),
  m_flame(findFile("flame.svg")),
  m_flame_godmode(findFile("flame_godmode.svg")),
  m_tap(findFile("tap.svg")),
  m_neckglow(findFile("neck_glow.svg")),
  m_drums(m_dev.device == input::DevType::DRUMS),
  m_engine(*this, m_drums, config["game/drum_promode"].b(), song.chart.has_bre)
{
	m_tracks->add_band(song.chart.band);
	if (!m_tracks->start(static_cast<std::size_t>(number)))
		throw std::logic_error(m_drums ? "No drum tracks found" : "No guitar tracks found");
	// Load 3D fret objects
	m_fretObj.load(findFile("fret.obj"));
	m_tappableObj.load(findFile("fret_tap.obj"));
	// Score calculator (TODO a better one)
	m_scoreText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_streakText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_pads = 5;
	finalizeTrackChange();
}

namespace {
	GuitarEngine::Settings readSettings() {
		GuitarEngine::Settings settings;
		settings.missPenalty = config["game/instrument_miss_penalty"].b();
		settings.missVolumePercent[to_underlying(GuitarEngine::Difficulty::KIDS)] = config["audio/miss_volume_kids"].ui();
		settings.missVolumePercent[to_underlying(GuitarEngine::Difficulty::SUPAEASY)] = config["audio/miss_volume_easy"].ui();
		settings.missVolumePercent[to_underlying(GuitarEngine::Difficulty::EASY)] = config["audio/miss_volume_medium"].ui();
		settings.missVolumePercent[to_underlying(GuitarEngine::Difficulty::MEDIUM)] = config["audio/miss_volume_hard"].ui();
		settings.missVolumePercent[to_underlying(GuitarEngine::Difficulty::AMAZING)] = config["audio/miss_volume_expert"].ui();
		return settings;
	}
}

void GuitarGraph::finalizeTrackChange() {
	auto search = m_neck ? instrument::Search::Keep : instrument::Search::Initial;
	if (!selectDifficulty(search))
		throw std::runtime_error("No difficulty levels found for track " + std::string(m_tracks->current()));
	m_neck = std::make_unique<Texture>(findFile(std::string(m_tracks->neck())));
	m_alternateNeck = TextureLoader::prefetch(m_tracks->alternate_neck());
	setupJoinMenu();
	if (search == instrument::Search::Keep) m_menu.nav.select(1, m_menu.rows.size());
}

bool GuitarGraph::selectLevel(int level) {
	auto const& band = m_song.chart.band;
	auto const& track = band.parts.at(band.part_index(m_tracks->current()));
	bool selected = m_engine.setDifficulty(track, Difficulty(level));
	// A supported but unusable track rebuilds the previous difficulty.
	if (selected || GuitarEngine::hasDifficulty(track, Difficulty(level)))
		m_effects->reset_hits(m_engine.chords().size());
	if (!selected) return false;
	m_recorder->chart(m_tracks->current(), static_cast<unsigned>(level));
	return true;
}

/// Core engine
void GuitarGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	m_recorder->frame(time);
	m_engine.settings = readSettings();
	m_engine.beginFrame(time);
	// Countdown to start
	double const notesBegin = m_engine.getNotesBeginTime();
	handleCountdown(time, notesBegin);
	// Handle all events
	for (input::InputEvent ev{}; m_dev.events->pop(ev); ) {
		auto control = route(ev, time);
		ev.button = control.button;
		if (control.hold) {
			m_engine.setPressed(control.panel, ev.value != 0.0);
			m_recorder->pressed(control.panel, m_engine.pressed(control.panel));
		}
		if (control.flash) m_effects->flash_button(control.panel);
		applyMenu(control);
		if (control.dispatch == instrument::Dispatch::Adjust) {
			adjustSelection();
			break;
		}
		if (control.dispatch == instrument::Dispatch::Reopen) {
			setupJoinMenu();
			m_menu.nav.open = true;
			break;
		}
		if (control.dispatch != instrument::Dispatch::Play || m_audio.isPaused()) continue;
		m_engine.input(time, ev);
		m_recorder->input(ev.button, ev.value, m_engine.whammy());
	}
	// Handle fret hold markers
	if (!m_drums) m_effects->hold_buttons(m_engine.core());
	m_engine.update(time);
	m_recorder->state(m_engine.score(), m_engine.streak(), m_engine.longestStreak(), m_engine.starmeter());
}

void GuitarGraph::saveReport() {
	recording::Options options{};
	options.instrument = m_drums ? recording::Instrument::Drums : recording::Instrument::Guitar;
	options.settings = readSettings();
	options.lefty = m_menu.lefty;
	options.pro = m_engine.proMode();
	options.bre = m_song.chart.has_bre;
	writeReport(*m_recorder, m_song.chart.midi.bytes.empty() ? m_song.filename : assets::path(m_song.chart.midi), options);
}

void GuitarGraph::onStarpowerActivated() {
	m_popups.push_back(Popup(_("God Mode\nActivated!"),
	  Color(0.3f, 0.0f, 1.0f), 0.666f, m_popupText.get(), _("Mistakes ignored!"), &m_text));
}

void GuitarGraph::onSoloEnded(unsigned percent) {
	m_popups.push_back(Popup(std::to_string(percent) + " %",
	  Color(0.0f, 0.8f, 0.0f), 1.0f, m_popupText.get()));
}

void GuitarGraph::onBigStreak(int streak) {
	m_popups.push_back(Popup(std::to_string(unsigned(streak)) + "\n" + _("Streak!"),
	  Color(1.0f, 0.0f, 0.0f), 1.0f, m_popupText.get()));
}

void GuitarGraph::onChordPassed(double time) {
	m_player.note_passed(time);
}

void GuitarGraph::onMiss(int fret) {
	if (fret < 0) fret = static_cast<int>(std::rand());
	m_audio.playSample(std::string(instrument::miss_sample(m_drums, static_cast<unsigned>(fret))));
}

void GuitarGraph::onFlame(unsigned fret) { m_effects->ignite(fret); }
void GuitarGraph::onDrumKick() { m_effects->kick(); }
void GuitarGraph::onErrorMeter(double error) { m_effects->timing(error); }

void GuitarGraph::drawNotes(double time) {
	glutil::UseDepthTest depthtest;
	auto fill = m_effects->prepare_notes(m_engine.core(), time, joining(time), m_visible);
	if (fill.visible) drawDrumfill(fill.begin, fill.end);
	for (auto const& note: m_visible) drawNote(note);
}

float GuitarGraph::neckWidth() const {
	return static_cast<float>(std::min(0.5, m_width.get()));
}

void GuitarGraph::drawNeckStuff(double time) {
	auto jump = m_drums ? m_effects->jump() : 0.0f;
	auto& window = m_game.getWindow();
	ViewTrans trans(window, display::neck_transform(virtH(), g_angle, neckWidth(), jump));

	// Draw the neck
	{
		UseTexture tex(m_game.getWindow(), *m_neck);
		m_engine.core().neck_strip(time, {m_song.chart.timeline.beats.data(), m_song.chart.timeline.beats.size()}, m_vertices);
		drawStrip(m_vertices);
	}

	if (!menuOpen()) {
		// Draw the cursor
		{
			float level = m_effects->brightness(0);
			ColorTrans c(window, Color(level, level, level));
			drawBar(0.0f, 0.01f);
		}
		// Fret buttons on cursor
		for (unsigned fret = m_drums; fret < m_pads; ++fret) {
			float x = getFretX(fret);
			float l = m_effects->brightness(fret + !m_drums);
			// The note head
			{
				ColorTrans c(window, toColor(m_engine.core().fret_tint(fret, time))); // Get a color for the fret and adjust it if GodMode is on
				m_button.dimensions.center(instrument::fret_y(0.0f)).middle(x);
				m_button.draw(window);
			}
			// Tap note indicator
			{
				ColorTrans c(window, Color(l, l, l));
				m_tap.dimensions = m_button.dimensions;
				m_tap.draw(window);
			}
		}
	}

	drawNotes(time);

	for (unsigned fret = 0; fret < m_pads; ++fret) {
		bool powered = !(m_drums && fret == 0) && m_engine.starpower() > 0.01f;
		m_effects->flames(fret, m_drums, m_menu.lefty, m_vertices);
		if (!m_vertices.empty()) {
			UseTexture texture(window, powered ? m_flame_godmode : m_flame);
			drawQuads(m_vertices);
		}
	}

	UseShader us(getShader(window, "color"));
	m_effects->meter(m_vertices);
	drawQuads(m_vertices);
}

/// Main drawing function (projection, neck, cursor...)
void GuitarGraph::draw(double time) {
	glutil::GLErrorChecker ec("GuitarGraph::draw");
	auto& window = m_game.getWindow();
	ViewTrans view(window, static_cast<float>(m_cx.get()), 0.0f, 0.75f);  // Apply a per-player local perspective

	drawNeckStuff(time);

	auto glow = m_effects->neck_glow().channels;
	if (glow[3] > 0.0f) {
		// Neck glow drawing
		ColorTrans c(window, display::diagonal(glow[0], glow[1], glow[2], glow[3]));
		m_neckglow.dimensions.screenBottom(0.0f).middle().fixedWidth(neckWidth());
		m_neckglow.draw(window);
	}

	drawInfo(time); // Go draw some texts and other interface stuff
	// Drawing changes game state (passed chords, notes under drum fills) and reads animated values
	m_recorder->draw(time);
}

void GuitarGraph::drawNote(instrument::RenderedFret const& note) {
	auto& window = m_game.getWindow();
	auto color = toColor(note.color);
	if (note.kick) {
		ColorTrans c(window, color);
		drawBar(note.begin, 0.015f);
		return;
	}
	float x = getFretX(note.fret);
	auto const& head = note.head;
	if (head.sustain) {
		UseTexture tblock(window, note.glow ? m_tail_glow : m_tail);
		instrument::tail(head, note.glow, m_audio.getPosition(), note.whammy, m_strip);
		// Share the original RNG sequence with the controller and menu.
		for (auto& row: m_strip) if (row.shake) {
			for (auto& v: row.noise) v = float(std::rand()) / float(RAND_MAX) - 0.5f;
		}
		instrument::tail_strip(x, {m_strip.data(), m_strip.size()}, {{color.r, color.g, color.b, color.a}}, note.whammy, m_vertices);
		glDisable(GL_DEPTH_TEST);
		drawStrip(m_vertices);
		glEnable(GL_DEPTH_TEST);
		ColorTrans c(window, color);
		m_fretObj.draw(window, x, head.y, 0.0f);
	} else {
		ColorTrans c(window, color);
		m_fretObj.draw(window, x, head.y, 0.0f, head.scale);
	}
	// Hammer note caps
	if (note.cap > 0.0f) {
		ColorTrans c(window, Color(note.cap, note.cap, note.cap, note.cap_scale));
		m_tappableObj.draw(window, x, head.cap, 0.0f, note.cap_scale);
	}
}

/// Draws a drum fill
void GuitarGraph::drawDrumfill(double tBeg, double tEnd) {
	auto& window = m_game.getWindow();
	instrument::fill_strip(tBeg, tEnd, m_strip);
	for (unsigned fret = m_drums; fret < m_pads; ++fret) {
		UseTexture tblock(window, m_tail_drumfill);
		instrument::tail_strip(instrument::fret_x(fret, m_drums, false), {m_strip.data(), m_strip.size()},
			instrument::fret_color(fret, m_drums), 0.0f, m_vertices);
		drawStrip(m_vertices);
	}
}

/// Draw popups and other info texts
void GuitarGraph::drawInfo(double time) {
	auto& window = m_game.getWindow();
	// Draw score/streak counters
	if (!menuOpen()) {
		Transform trans(window, display::translation(0.0f, 0.0f, -0.5f));  // Add some depth
		double w = neckWidth();
		float xcor = static_cast<float>(0.53f * w);
		float h = static_cast<float>(0.15f * w);
		// Draw scores
		{
			ColorTrans c(window, Color(0.1f, 0.3f, 1.0f, 0.9f));
			m_scoreText->render(fmt::format("{:04d}", getScore()));
			m_scoreText->dimensions().middle(-xcor).fixedHeight(h).screenBottom(-0.22f);
			m_scoreText->draw(window);
		}
		// Draw streak counter
		{
			ColorTrans c(window, Color(0.6f, 0.6f, 0.7f, 0.95f));
			m_streakText->render(std::to_string(unsigned(m_engine.streak())) + "/"
			  + std::to_string(unsigned(m_engine.longestStreak())));
			m_streakText->dimensions().middle(-xcor).fixedHeight(h*0.75f).screenBottom(-0.18f);
			m_streakText->draw(window);
		}
	}
	// Status text at the bottom
	{
		ColorTrans c(window, Color::alpha(static_cast<float>(std::abs(std::fmod(time, 1.0) - 0.5) * 2.0)));
		if (canActivateStarpower()) {
			m_text.dimensions.screenBottom(-0.02f).middle(-0.12f);
			if (!m_drums)
				m_text.draw(window, _("God Mode Ready!"));
			else if (m_engine.drumfillIt() != m_engine.drumfills().end() && time >= m_engine.drumfillIt()->begin && time <= m_engine.drumfillIt()->end)
				m_text.draw(window, _("Drum Fill!"));
		} else if (m_engine.solo()) {
			m_text.dimensions.screenBottom(-0.02f).middle(-0.03f);
			m_text.draw(window, _("Solo!"));
		}
	}
	drawPopups();
}

/// Draw a bar for drum bass pedal/note
void GuitarGraph::drawBar(double time, float h) {
	auto& window = m_game.getWindow();
	UseShader shader(getShader(window, "color"));
	instrument::bar(time, h, m_vertices);
	drawStrip(m_vertices);
}
