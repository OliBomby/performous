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
	_("God Mode\nActivated!") _("Mistakes ignored!")
	#endif
	const float g_angle = 1.4f; // How many radians to rotate the fretboards

	Color toColor(instrument::Tint tint) {
		auto const& c = tint.channels;
		return Color(c[0], c[1], c[2], c[3]);
	}

	void drawStrip(rust::Slice<textures::Vertex const> vertices) {
		glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}

	void drawTriangles(rust::Slice<textures::Vertex const> vertices) {
		glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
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
  m_session(instrument::band_session(m_drums, config["game/drum_promode"].b(), song.chart.has_bre))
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
	finalizeTrackChange();
}

namespace {
	instrument::Settings readSettings() {
		return {config["game/instrument_miss_penalty"].b(), {
			config["audio/miss_volume_kids"].ui(),
			config["audio/miss_volume_easy"].ui(),
			config["audio/miss_volume_medium"].ui(),
			config["audio/miss_volume_hard"].ui(),
			config["audio/miss_volume_expert"].ui()
		}};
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
	return m_session->select_part(track, static_cast<unsigned>(level));
}

/// Core engine
namespace {
	struct BandSignals final: instrument::BandSignals {
		explicit BandSignals(Audio& output): audio(output) {}
		bool paused() const noexcept override { return audio.isPaused(); }
		double noise() const noexcept override { return std::rand() / double(RAND_MAX); }
		void drum_hit(double time, std::uint32_t layer, std::uint32_t fret) const override {
			SpdLogger::debug(LogSystem::INSTRUMENTS, "DrumHit={}, Layer={}, Fret={}.", time, layer, fret);
		}
		std::uint32_t random_index() const noexcept override { return std::rand(); }
		void sample(rust::Str name) const override { audio.playSample(std::string(name)); }
		rust::String message(rust::Str key) const override { return _(std::string(key)); }
		Audio& audio;
	};
}

void GuitarGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	double const notesBegin = m_session->start_frame(time, readSettings());
	handleCountdown(time, notesBegin);
	BandSignals signals(m_audio);
	auto batch = m_session->events(m_dev, m_player, m_menu, *m_tracks, *m_overlay, signals);
	if (batch.end == instrument::BatchEnd::Adjust) {
		batch.deliver(*this);
	} else if (batch.end == instrument::BatchEnd::Reopen) {
		setupJoinMenu();
		m_menu.nav.open = true;
	}
	m_session->finish(m_player, *m_overlay, signals);
}

void GuitarGraph::saveReport() {
	recording::Options options{};
	options.instrument = m_drums ? recording::Instrument::Drums : recording::Instrument::Guitar;
	options.settings = readSettings();
	options.lefty = m_menu.lefty;
	options.pro = m_session->game().pro_mode();
	options.bre = m_song.chart.has_bre;
	writeReport(m_session->report(), m_song.chart.midi.bytes.empty() ? m_song.filename() : assets::path(m_song.chart.midi), options);
}

// Keep each binding alive until its last draw, including the fret model
// after a sustain. The Rust session owns and reuses all geometry buffers.
struct GuitarGraph::Painter final: instrument::NeckPainter {
	GuitarGraph& graph;
	Window& window;
	std::optional<glutil::UseDepthTest> depth;
	std::optional<UseTexture> texture;
	std::optional<UseShader> shader;

	Painter(GuitarGraph& g, Window& w): graph(g), window(w) { texture.emplace(window, *graph.m_neck); }
	void board(Vertices vertices) override {
		drawStrip(vertices);
		texture.reset();
	}
	void bar(instrument::Tint color, Vertices vertices) override {
		ColorTrans c(window, toColor(color));
		UseShader use(window.programs().color);
		drawStrip(vertices);
	}
	void button(float x, float y, instrument::Tint color, float level) override {
		{
			ColorTrans c(window, toColor(color));
			graph.m_button.dimensions.center(y).middle(x);
			graph.m_button.draw(window);
		}
		ColorTrans c(window, Color(level, level, level));
		graph.m_tap.dimensions = graph.m_button.dimensions;
		graph.m_tap.draw(window);
	}
	void begin_notes() override { depth.emplace(); }
	void fill(Vertices vertices) override {
		UseTexture block(window, graph.m_tail_drumfill);
		drawStrip(vertices);
	}
	double begin_tail(bool glow) override {
		texture.emplace(window, glow ? graph.m_tail_glow : graph.m_tail);
		return graph.m_audio.getPosition();
	}
	void shake(rust::Slice<instrument::TailRow> rows) const noexcept override {
		for (auto& row: rows) if (row.shake) {
			for (auto& value: row.noise) value = float(std::rand()) / float(RAND_MAX) - 0.5f;
		}
	}
	void tail(Vertices vertices) override {
		glDisable(GL_DEPTH_TEST);
		drawStrip(vertices);
		glEnable(GL_DEPTH_TEST);
	}
	void head(float x, float y, float scale, instrument::Tint color) override {
		{
			ColorTrans c(window, toColor(color));
			graph.m_fretObj.draw(window, x, y, 0.0f, scale);
		}
		texture.reset();
	}
	void cap(float x, float y, float scale, float brightness) override {
		ColorTrans c(window, Color(brightness, brightness, brightness, scale));
		graph.m_tappableObj.draw(window, x, y, 0.0f, scale);
	}
	void end_notes() noexcept override { depth.reset(); }
	void flames(bool powered, Vertices vertices) override {
		UseTexture flame(window, powered ? graph.m_flame_godmode : graph.m_flame);
		drawTriangles(vertices);
	}
	void begin_meter() override { shader.emplace(window.programs().color); }
	void meter(Vertices vertices) override { drawTriangles(vertices); }
};

void GuitarGraph::drawNeckStuff(double time) {
	auto jump = m_drums ? m_session->effects().jump() : 0.0f;
	auto& window = m_game.getWindow();
	ViewTrans trans(window, display::neck_transform(virtH(), g_angle, m_overlay->neck_width(), jump));
	Painter painter(*this, window);
	auto const& beats = m_song.chart.timeline.beats;
	m_session->draw_neck({time, joining(time), menuOpen(), m_menu.lefty}, {beats.data(), beats.size()}, painter);
}

/// Main drawing function (projection, neck, cursor...)
void GuitarGraph::draw(double time) {
	glutil::GLErrorChecker ec("GuitarGraph::draw");
	auto& window = m_game.getWindow();
	ViewTrans view(window, m_overlay->center(), 0.0f, 0.75f);  // Apply a per-player local perspective

	drawNeckStuff(time);

	auto glow = m_session->effects().neck_glow().channels;
	if (glow[3] > 0.0f) {
		// Neck glow drawing
		ColorTrans c(window, display::diagonal(glow[0], glow[1], glow[2], glow[3]));
		m_neckglow.dimensions.screen_bottom(0.0f).middle(0.0f).fixed_width(m_overlay->neck_width());
		m_neckglow.draw(window);
	}

	drawInfo(time); // Go draw some texts and other interface stuff
	// Drawing changes game state (passed chords, notes under drum fills) and reads animated values
	m_session->record_draw(time);
}

/// Draw popups and other info texts
void GuitarGraph::drawInfo(double time) {
	auto& window = m_game.getWindow();
	// Draw score/streak counters
	if (!menuOpen()) {
		Transform trans(window, display::translation(0.0f, 0.0f, -0.5f));  // Add some depth
		double w = m_overlay->neck_width();
		float xcor = static_cast<float>(0.53f * w);
		float h = static_cast<float>(0.15f * w);
		// Draw scores
		{
			ColorTrans c(window, Color(0.1f, 0.3f, 1.0f, 0.9f));
			m_scoreText->render(fmt::format("{:04d}", getScore()));
			m_scoreText->dimensions().middle(-xcor).fixed_height(h).screen_bottom(-0.22f);
			m_scoreText->draw(window);
		}
		// Draw streak counter
		{
			ColorTrans c(window, Color(0.6f, 0.6f, 0.7f, 0.95f));
			m_streakText->render(std::to_string(unsigned(m_session->game().state().streak)) + "/"
			  + std::to_string(unsigned(m_session->game().state().longest)));
			m_streakText->dimensions().middle(-xcor).fixed_height(h*0.75f).screen_bottom(-0.18f);
			m_streakText->draw(window);
		}
	}
	// Status text at the bottom
	{
		ColorTrans c(window, Color::alpha(static_cast<float>(std::abs(std::fmod(time, 1.0) - 0.5) * 2.0)));
		using instrument::BandHint;
		auto hint = m_session->hint(time);
		if (hint == BandHint::Power || hint == BandHint::Fill) {
			m_text.dimensions.screen_bottom(-0.02f).middle(-0.12f);
			m_text.draw(window, hint == BandHint::Power ? _("God Mode Ready!") : _("Drum Fill!"));
		} else if (hint == BandHint::Solo) {
			m_text.dimensions.screen_bottom(-0.02f).middle(-0.03f);
			m_text.draw(window, _("Solo!"));
		}
	}
	drawPopups();
}
