#include "instrumentgraph.hh"
#include "i18n.hh"
#include "graphic/glutil.hh"
#include "theme.hh"
#include "song.hh"
#include "graphic/view_trans.hh"
#include "config.hh"
#include "assets.hh"
#include "log.hh"

InstrumentGraph::InstrumentGraph(Game &game, Audio& audio, Song const& song, input::Claim dev):
  m_game(game),
  m_audio(audio), m_song(song),
  m_dev(std::move(dev)),
  m_menu(instrument::panel()),
  m_tracks(instrument::tracks(m_dev.device)),
  m_button(findFile("button.svg")),
  m_arrow_up(findFile("arrow_button_up.svg")),
  m_arrow_down(findFile("arrow_button_down.svg")),
  m_arrow_left(findFile("arrow_button_left.svg")),
  m_arrow_right(findFile("arrow_button_right.svg")),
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

std::string InstrumentGraph::getModeId() const {
	return std::string(m_tracks->mode_name(currentLevel(), isKeyboard()));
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

void InstrumentGraph::toggleMenu(int forcestate) {
	m_menu.nav.open = forcestate == 1 || (forcestate != 0 && !m_menu.nav.open);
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
	th.back_h.dimensions.fixedHeight(0.08f);
	m_arrow_up.dimensions.stretch(0.05f, 0.05f);
	m_arrow_down.dimensions.stretch(0.05f, 0.05f);
	m_arrow_left.dimensions.stretch(0.05f, 0.05f);
	m_arrow_right.dimensions.stretch(0.05f, 0.05f);
	auto const& cur = m_menu.rows.at(m_menu.nav.selected);
	float w = m_menuDimensions.w();
	auto layout = instrument::menu(getGraphType(), isKeyboard(), m_menu.lefty, w, m_overlay->width(),
		th.option_selected.h(), m_menu.rows.size());
	Transform trans(window, display::scale(layout.scale, layout.scale, layout.scale));
	th.bg.dimensions.middle().center().stretch(w, layout.height);
	th.bg.draw(window);
	auto arrow = [&](Texture& texture, float x, float y) {
		texture.dimensions.middle(x).center(y);
		texture.draw(window);
	};
	auto hint = [&](char key, float y, bool left = true) {
		std::string label(1, key);
		auto& text = th.getCachedOption(label);
		if (left) text.dimensions.left(layout.hint_left).center(y);
		else text.dimensions.right(layout.hint_right).center(y);
		text.draw(window, label);
	};
	unsigned i = 0;
	for (auto const& row: m_menu.rows) {
		auto menutext = std::string(row.caption.name);
		auto& text = i == m_menu.nav.selected ? th.option_selected : th.getCachedOption(menutext);
		if (i == m_menu.nav.selected) {
			bool up = layout.up_down && i > 0;
			bool down = layout.up_down && i + 1 < m_menu.rows.size();
			arrow(m_arrow_left, layout.left, layout.y);
			arrow(m_arrow_right, layout.right, layout.y);
			if (up) arrow(m_arrow_up, layout.vertical, layout.y - layout.step);
			if (down) arrow(m_arrow_down, layout.vertical, layout.y + layout.step);
			if (layout.left_key) {
				hint(static_cast<char>(layout.left_key), layout.y);
				hint(static_cast<char>(layout.right_key), layout.y, false);
				if (layout.drum_keys && up) hint('I', layout.y - layout.step);
				if (layout.drum_keys && down) hint('O', layout.y + layout.step);
			}
		}
		ColorTrans c(window, Color::alpha(row.enabled ? 1.0f : 0.5f));
		text.dimensions.middle(layout.text).center(layout.y);
		text.draw(window, menutext);
		layout.advance(text.w());
		++i;
	}
	// Draw comment text
	if (!cur.caption.comment.empty()) {
		//th.comment_bg.dimensions.middle().screenBottom(-0.2);
		//th.comment_bg.draw();
		th.comment.dimensions.middle().screenBottom(-0.12f);
		th.comment.draw(window, std::string(cur.caption.comment));
	}
	// Save the calculated menu dimensions
	m_menuDimensions.stretch(layout.widest, layout.height);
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
			m_popupText->dimensions().center(frame.y).middle().stretch(0.2f, 0.2f);
			m_popupText->draw(window);
		}
		if (!row.info.empty()) {
			m_text.dimensions.screenBottom(-0.02f).middle(-0.12f);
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
