#include "instrumentgraph.hh"
#include "i18n.hh"
#include "unicode.hh"
#include "graphic/glutil.hh"
#include "graphic/text_renderer.hh"
#include "opengl_text.hh"
#include "song.hh"
#include "graphic/view_trans.hh"
#include "config.hh"
#include "assets.hh"
#include "log.hh"

#include <algorithm>

InstrumentGraph::InstrumentGraph(Game &game, devices::Session& audio, Song const& song, input::Claim dev):
  m_game(game),
  m_audio(audio), m_song(song),
  m_dev(std::move(dev)),
  m_menu(instrument::panel()),
  m_tracks(instrument::tracks(m_dev.device)),
  m_button(findFile("button.svg")),
  m_arrows{Texture(findFile("arrow_button_up.svg")), Texture(findFile("arrow_button_down.svg")),
           Texture(findFile("arrow_button_left.svg")), Texture(findFile("arrow_button_right.svg"))},
  m_text(notegraph::load_label(TextRenderer{}, "sing_timetxt.svg", config["graphic/text_lod"].f())),
  m_player(instrument::participate(m_audio.output().position()))
{
	m_popupText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_popup_text.svg"), config["graphic/text_lod"].f());
	m_menuTheme = std::make_unique<notegraph::InstrumentMenuTheme>(notegraph::instrument_menu_theme(TextRenderer{}));
}

InstrumentGraph::~InstrumentGraph() = default;  // For destruction of unique_ptrs (only forward-declared in header)

std::string InstrumentGraph::getTrack() const {
	return _(std::string(m_tracks->current()));
}

std::string InstrumentGraph::getDifficultyString() const {
	return _(std::string(instrument::level_name(getGraphType(), currentLevel())));
}

rust::String InstrumentGraph::modeTitle() const {
	return UnicodeUtil::toTitle(std::string(m_tracks->mode_name(currentLevel(), isKeyboard())));
}

void InstrumentGraph::setTrack(std::string const& name) {
	if (m_tracks->choose(name)) finalizeTrackChange();
}

void InstrumentGraph::changeTrack(int dir) {
	m_tracks->cycle(dir);
	finalizeTrackChange();
}

bool InstrumentGraph::selectDifficulty(instrument::Search search, int delta) {
	for (int level: m_tracks->candidates(search, currentLevel(), delta))
		if (selectLevel(level)) return true;
	return false;
}

void InstrumentGraph::changeDifficulty(int dir) {
	selectDifficulty(instrument::Search::Step, dir);
}

std::string InstrumentGraph::leftyComment() const {
	if (getGraphType() == input::DevType::DANCEPAD) return {};
	return _("Toggle lefty-mode") + "\n (" + (m_menu.lefty ? _("ON") : _("OFF")) + ")";
}

void InstrumentGraph::setupJoinMenu() {
	if (!m_menu.join(*m_tracks, currentLevel(), {
		{_("Ready!"), _("Start performing!")},
		{getTrack(), _("Select track")},
		{getDifficultyString(), _("Select difficulty")},
		{_("Lefty-mode"), leftyComment()},
		{_("Quit"), _("Exit to song browser")}
	})) throw std::runtime_error("No difficulty levels found for track " + std::string(m_tracks->current()));
}

void InstrumentGraph::updateJoinMenu() {
	m_menu.refresh(getTrack(), getDifficultyString(), leftyComment());
}

void InstrumentGraph::activate(rust::Str screen) {
	m_game.activateScreen(std::string(screen));
}

instrument::Change InstrumentGraph::adjustment() {
	return m_tracks->adjust(m_menu, currentLevel());
}

void InstrumentGraph::rejoin() {
	m_player.unjoin(m_menu);
	resetPerformance();
	setupJoinMenu();
	m_dev.wake();
}

void InstrumentGraph::setupPauseMenu() {
	m_menu.pause(canSaveReport(), {
		{_("Resume"), _("Back to performing!")},
		{_("Save for a bug report"), _("Save this game so that it\ncan be attached to a bug report")},
		{_("Rejoin"), _("Change selections")},
		{_("Restart"), _("Start the song\nfrom the beginning")},
		{_("Quit"), _("Exit to song browser")}
	});
}

void InstrumentGraph::doUpdates() {
	if (m_player.show_pause_menu(menuOpen())) {
		setupPauseMenu();
	}
}

namespace {
	struct PanelPainter final: instrument::MenuPainter {
		Window& window;
		notegraph::InstrumentMenuTheme& theme;
		std::array<Texture, 4>& arrows;
		PanelPainter(Window& w, notegraph::InstrumentMenuTheme& t, std::array<Texture, 4>& a):
		  window(w), theme(t), arrows(a) {}

		void key_hint(Text text, textures::Layout const& area) override {
			theme.options->draw_option(TextRenderer{}, window, text, area, virtH());
		}

		void arrow(std::size_t index, textures::Layout const& area) override {
			auto& image = arrows.at(index);
			image.dimensions = area;
			image.draw(window);
		}

		float label(Text text, textures::Layout const& area, float alpha, bool selected) override {
			ColorTrans c(window, Color::alpha(alpha));
			if (!selected) return theme.options->draw_option(TextRenderer{}, window, text, area, virtH());
			theme.option_selected.dimensions = area;
			theme.option_selected.draw_bytes(TextRenderer{}, window, text);
			return theme.option_selected.size.width;
		}

		void comment(Text text) override {
			theme.comment.dimensions.middle(0.0f).screen_bottom(-0.12f);
			theme.comment.draw_bytes(TextRenderer{}, window, text);
		}
	};
}

void InstrumentGraph::drawMenu() {
	auto& window = m_game.getWindow();
	ViewTrans view(window, m_overlay->center(), 0.0f, 0.75f);  // Apply a per-player local perspective
	if (m_menu.rows.empty()) return;
	// The menu read the animated width before measuring its labels and
	// reads it again when scaling. Each read advances the animation.
	m_overlay->width();
	notegraph::InstrumentMenuTheme& th = *m_menuTheme;
	th.back_h->dimensions.fixed_height(0.08f);
	auto layout = m_menu.arrange(getGraphType(), isKeyboard(), m_overlay->width(), th.option_selected.size.height);
	Transform trans(window, display::scale(layout.scale, layout.scale, layout.scale));
	th.bg->dimensions.centered(0.0f, 0.0f).stretch(m_menu.width, layout.height);
	th.bg->draw(window);
	PanelPainter painter(window, th, m_arrows);
	m_menu.paint(layout, painter);
}

void InstrumentGraph::drawPopups() {
	struct Painter final: instrument::PopupPainter {
		Window& window;
		SvgTxtThemeSimple& popup;
		notegraph::Label& detail;
		Painter(Window& w, SvgTxtThemeSimple& p, notegraph::Label& d): window(w), popup(p), detail(d) {}
		void show_popup(instrument::Popup const& frame, instrument::Tint tint, Text message, Text info) override {
			auto const& c = tint.channels;
			ColorTrans color(window, Color(c[0], c[1], c[2], c[3]));
			popup.renderBytes(message);
			{
				Transform trans(window, display::translation(0.0f, 0.0f, frame.depth));
				popup.dimensions().centered(0.0f, frame.y).stretch(0.2f, 0.2f);
				popup.draw(window);
			}
			if (!info.empty()) {
				detail.dimensions.screen_bottom(-0.02f).middle(-0.12f);
				detail.draw_bytes(TextRenderer{}, window, info);
			}
		}
	} painter(m_game.getWindow(), *m_popupText, m_text);
	m_overlay->paint_popups(painter);
}

void InstrumentGraph::onBigStreak(int streak) {
	m_overlay->streak(static_cast<unsigned>(streak), _("Streak!"));
}

void InstrumentGraph::handleCountdown(double time, double firstNote) {
	m_overlay->countdown(m_player, time, firstNote);
}

void InstrumentGraph::writeReport(recording::Recorder const& recorder, fs::path const& notesFile,
	recording::Options options) {
	try {
		options.source = m_dev.source.kind;
		options.delay = config["audio/controller_delay"].f();
		auto root = PathCache::getDataDir().u8string();
		auto notes = notesFile.u8string();
		auto name = options.instrument == recording::Instrument::Dance
			? recorder.save_dance(assets::bytes(root), assets::bytes(notes), VERSION, options, m_song.dance)
			: recorder.save_band(assets::bytes(root), assets::bytes(notes), VERSION, options, m_song.band);
		auto file = assets::path({name.data(), name.size()});
		SpdLogger::notice(LogSystem::INSTRUMENTS, "Game report saved, path={}", file);
		m_game.flashMessage(_("Saved for a bug report:") + std::string("\n") + file.filename().string());
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::INSTRUMENTS, "Cannot save the game report: {}", e.what());
		m_game.flashMessage(_("Could not save the game for a bug report"));
	}
}
