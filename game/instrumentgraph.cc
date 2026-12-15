#include "instrumentgraph.hh"
#include "i18n.hh"
#include "unicode.hh"
#include "graphic/glutil.hh"
#include "theme.hh"
#include "song.hh"
#include "graphic/view_trans.hh"
#include "config.hh"
#include "assets.hh"
#include "log.hh"

#include <algorithm>

InstrumentGraph::InstrumentGraph(Game &game, Audio& audio, Song const& song, input::Claim dev):
  m_game(game),
  m_audio(audio), m_song(song),
  m_dev(std::move(dev)),
  m_menu(instrument::panel()),
  m_tracks(instrument::tracks(m_dev.device)),
  m_button(findFile("button.svg")),
  m_arrows{Texture(findFile("arrow_button_up.svg")), Texture(findFile("arrow_button_down.svg")),
           Texture(findFile("arrow_button_left.svg")), Texture(findFile("arrow_button_right.svg"))},
  m_text(findFile("sing_timetxt.svg"), config["graphic/text_lod"].f()),
  m_pads(),
  m_player(instrument::participate(m_audio.getPosition()))
{
	m_popupText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_popup_text.svg"), config["graphic/text_lod"].f());
	m_menuTheme = std::make_unique<ThemeInstrumentMenu>();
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

void InstrumentGraph::adjustSelection() {
	auto change = m_tracks->adjust(m_menu, currentLevel());
	using instrument::Choice;
	switch (change.choice) {
		case Choice::Track: finalizeTrackChange(); break;
		case Choice::Level: selectLevel(change.level); break;
		case Choice::Rejoin: {
			unjoin();
			resetPerformance();
			setupJoinMenu();
			input::InputEvent wake{};
			wake.button = to_underlying(input::ButtonId::GENERIC_UNASSIGNED);
			m_dev.events->push(wake);
			break;
		}
		case Choice::Keep: break;
	}
	updateJoinMenu();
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

void InstrumentGraph::togglePause(int) {
	m_audio.togglePause();
}

void InstrumentGraph::quit(int) {
	m_game.activateScreen("Songs");
}

instrument::Route InstrumentGraph::route(input::InputEvent const& event, double time) {
	return m_player.route({getGraphType(), isKeyboard(), m_menu.lefty, menuOpen(), event.source.kind,
		event.nav, event.button, event.value}, time);
}

void InstrumentGraph::applyMenu(instrument::Route const& route) {
	if (route.action == instrument::Action::Idle && !route.fret_action) return;
	using instrument::PanelEffect;
	for (auto const& response: m_menu.apply(route, *m_tracks)) {
		switch (response.effect) {
			case PanelEffect::Idle: break;
			case PanelEffect::Changed:
				SpdLogger::debug(LogSystem::LOGGER, "Trying to change value for menu option={}", std::string(response.name));
				break;
			case PanelEffect::Report:
				SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", std::string(response.name));
				saveReport();
				break;
			case PanelEffect::Restart:
				SpdLogger::debug(LogSystem::LOGGER, "Entering screen=Sing...");
				m_game.activateScreen("Sing");
				break;
			case PanelEffect::Quit:
				SpdLogger::debug(LogSystem::LOGGER, "Entering screen=Songs...");
				m_game.activateScreen("Songs");
				break;
		}
	}
}

void InstrumentGraph::drawMenu() {
	auto& window = m_game.getWindow();
	ViewTrans view(window, m_overlay->center(), 0.0f, 0.75f);  // Apply a per-player local perspective
	if (m_menu.rows.empty()) return;
	// The menu read the animated width before measuring its labels and
	// reads it again when scaling. Each read advances the animation.
	m_overlay->width();
	ThemeInstrumentMenu& th = *m_menuTheme;
	th.back_h.dimensions.fixed_height(0.08f);
	auto layout = m_menu.arrange(getGraphType(), isKeyboard(), m_overlay->width(), th.option_selected.h());
	auto const& cur = m_menu.rows.at(m_menu.nav.selected);
	Transform trans(window, display::scale(layout.scale, layout.scale, layout.scale));
	th.bg.dimensions.centered(0.0f, 0.0f).stretch(m_menu.width, layout.height);
	th.bg.draw(window);
	float widest = 0.0f;
	for (auto const& row: m_menu.rows) {
		auto label = std::string(row.caption.name);
		if (row.selected) {
			for (auto const& mark: m_menu.marks) {
				if (mark.key) {
					std::string key(1, static_cast<char>(mark.key));
					auto area = textures::layout(0);
					if (mark.kind == instrument::MarkKind::LeftKey) area.left_at(mark.x);
					else area.right_at(mark.x);
					drawOption(window, *th.options, key, area.center(mark.y));
				} else {
					auto& arrow = m_arrows.at(to_underlying(mark.kind));
					arrow.dimensions.stretch(0.05f, 0.05f).centered(mark.x, mark.y);
					arrow.draw(window);
				}
			}
		}
		ColorTrans c(window, Color::alpha(row.alpha));
		auto area = textures::layout(0);
		area.centered(layout.text, row.y);
		if (row.selected) {
			th.option_selected.dimensions = area;
			th.option_selected.draw(window, label);
			widest = std::max(widest, th.option_selected.w());
		} else {
			widest = std::max(widest, drawOption(window, *th.options, label, area));
		}
	}
	if (!cur.caption.comment.empty()) {
		th.comment.dimensions.middle(0.0f).screen_bottom(-0.12f);
		th.comment.draw(window, std::string(cur.caption.comment));
	}
	m_menu.measure(layout, widest);
}

void InstrumentGraph::drawPopups() {
	for (std::size_t i = 0; ; ++i) {
		auto next = m_overlay->next_popup(i);
		if (next.empty()) break;
		auto const& row = next[0];
		auto const& frame = row.frame;
		auto& window = m_game.getWindow();
		ColorTrans color(window, Color(row.color[0], row.color[1], row.color[2], frame.alpha));
		m_popupText->render(std::string(row.message));
		{
			Transform trans(window, display::translation(0.0f, 0.0f, frame.depth));
			m_popupText->dimensions().centered(0.0f, frame.y).stretch(0.2f, 0.2f);
			m_popupText->draw(window);
		}
		if (!row.info.empty()) {
			m_text.dimensions.screen_bottom(-0.02f).middle(-0.12f);
			m_text.draw(window, std::string(row.info));
		}
	}
}

void InstrumentGraph::onBigStreak(int streak) {
	m_overlay->streak(static_cast<unsigned>(streak), _("Streak!"));
}

void InstrumentGraph::handleCountdown(double time, double firstNote) {
	m_overlay->countdown(m_player, time, firstNote);
}

void InstrumentGraph::unjoin() {
	m_player = instrument::participate(getNaN());
	m_menu.rejoin = false;
}

void InstrumentGraph::writeReport(recording::Recorder const& recorder, fs::path const& notesFile,
	recording::Options options) {
	try {
		options.source = m_dev.source.kind;
		options.delay = config["audio/controller_delay"].f();
		auto root = PathCache::getDataDir().u8string();
		auto notes = notesFile.u8string();
		auto name = options.instrument == recording::Instrument::Dance
			? recorder.save_dance(assets::bytes(root), assets::bytes(notes), VERSION, options, m_song.chart.dance)
			: recorder.save_band(assets::bytes(root), assets::bytes(notes), VERSION, options, m_song.chart.band);
		auto file = assets::path({name.data(), name.size()});
		SpdLogger::notice(LogSystem::INSTRUMENTS, "Game report saved, path={}", file);
		m_game.flashMessage(_("Saved for a bug report:") + std::string("\n") + file.filename().string());
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::INSTRUMENTS, "Cannot save the game report: {}", e.what());
		m_game.flashMessage(_("Could not save the game for a bug report"));
	}
}
