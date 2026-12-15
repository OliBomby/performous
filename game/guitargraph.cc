#include "guitargraph.hh"

#include "configuration.hh"
#include "fs.hh"
#include "assets.hh"
#include "log.hh"
#include "song.hh"
#include "i18n.hh"

#include <cstdlib>
#include <stdexcept>

namespace {
	#if 0 // Here is some dummy gettext calls to populate the dictionary
	_("Kids") _("Easy") _("Medium") _("Hard") _("Expert")
	_("God Mode\nActivated!") _("Mistakes ignored!")
	_("God Mode Ready!") _("Drum Fill!") _("Solo!")
	#endif
	// Each call borrows the window only while issuing GL commands. The
	// guards restore depth and shader state on all exits from the draw.
	struct Batch final: instrument::Primitives {
		std::optional<glutil::UseDepthTest> test;
		std::optional<UseTexture> texture;
		std::optional<UseShader> shader;

		void bind(Window& window, Texture const& image) override { texture.emplace(window, image); }
		void solid(Window& window) override { shader.emplace(window.programs().color); }
		void release() noexcept override {
			shader.reset();
			texture.reset();
		}
		void depth(bool enabled) override {
			if (enabled) test.emplace();
			else test.reset();
		}
		void strip(Vertices vertices, bool flat) const override {
			if (flat) glDisable(GL_DEPTH_TEST);
			glutil::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
			if (flat) glEnable(GL_DEPTH_TEST);
		}
		void triangles(Vertices vertices) const override {
			glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
		}
		void object(Window& window, Vertices vertices) const override {
			UseShader use(window.programs().object);
			triangles(vertices);
		}
		void shake(rust::Slice<instrument::TailRow> rows) const noexcept override {
			for (auto& row: rows) if (row.shake) {
				for (auto& value: row.noise) value = float(std::rand()) / float(RAND_MAX) - 0.5f;
			}
		}
	};
}

GuitarGraph::GuitarGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev, int number):
  InstrumentGraph(game, audio, song, std::move(dev)),
  m_drums(m_dev.device == input::DevType::DRUMS),
  m_neck(instrument::neck(TextRenderer{}, *m_tracks, song.band, static_cast<std::size_t>(number), m_drums)),
  m_session(instrument::band_session(m_drums, config["game/drum_promode"].b(), song.has_bre))
{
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
	auto search = m_neck->has_skin() ? instrument::Search::Keep : instrument::Search::Initial;
	if (!selectDifficulty(search))
		throw std::runtime_error("No difficulty levels found for track " + std::string(m_tracks->current()));
	m_neck->choose(TextRenderer{}, *m_tracks);
	m_alternateNeck = TextureLoader::prefetch(m_tracks->alternate_neck());
	setupJoinMenu();
	if (search == instrument::Search::Keep) m_menu.nav.select(1, m_menu.rows.size());
}

bool GuitarGraph::selectLevel(int level) {
	auto const& band = m_song.band;
	auto const& track = band.parts.at(band.part_index(m_tracks->current()));
	return m_session->select_part(track, static_cast<unsigned>(level));
}

/// Core engine
namespace {
	struct BandSignals final: instrument::BandSignals {
		explicit BandSignals(devices::Session& output): audio(output) {}
		bool paused() const noexcept override { return audio.output().paused(); }
		double noise() const noexcept override { return std::rand() / double(RAND_MAX); }
		void drum_hit(double time, std::uint32_t layer, std::uint32_t fret) const override {
			SpdLogger::debug(LogSystem::INSTRUMENTS, "DrumHit={}, Layer={}, Fret={}.", time, layer, fret);
		}
		std::uint32_t random_index() const noexcept override { return std::rand(); }
		void sample(rust::Str name) const override { audio.output().trigger(rust::String(name.data(), name.size())); }
		rust::String message(rust::Str key) const override { return _(std::string(key)); }
		devices::Session& audio;
	};
}

void GuitarGraph::engine() {
	double time = m_audio.output().position();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	double const notesBegin = m_session->start_frame(time, readSettings());
	handleCountdown(time, notesBegin);
	BandSignals signals(m_audio);
	auto batch = m_session->events(m_dev, m_ui.player, m_menu, *m_tracks, *m_overlay, signals);
	if (batch.end == instrument::BatchEnd::Adjust) {
		batch.deliver(*this);
	} else if (batch.end == instrument::BatchEnd::Reopen) {
		setupJoinMenu();
		m_menu.nav.open = true;
	}
	m_session->finish(m_ui.player, *m_overlay, signals);
}

void GuitarGraph::saveReport() {
	recording::Options options{};
	options.instrument = m_drums ? recording::Instrument::Drums : recording::Instrument::Guitar;
	options.settings = readSettings();
	options.lefty = m_menu.lefty;
	options.pro = m_session->game().pro_mode();
	options.bre = m_song.has_bre;
	writeReport(m_session->report(), m_song.midi.bytes.empty() ? songFilename(m_song) : assets::path(m_song.midi), options);
}

void GuitarGraph::draw(double time) {
	glutil::GLErrorChecker ec("GuitarGraph::draw");
	Batch batch;
	auto const& beats = m_song.timeline.beats;
	m_neck->draw(batch, m_game.getWindow(), *m_session, *m_ui.art, *m_overlay,
		{TextRenderer{}, m_audio.output(), {beats.data(), beats.size()}, time, joining(time), menuOpen(), m_menu.lefty});
}
