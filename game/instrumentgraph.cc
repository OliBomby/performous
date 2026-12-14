#include "instrumentgraph.hh"
#include "i18n.hh"
#include "graphic/glutil.hh"
#include "theme.hh"
#include "song.hh"
#include "graphic/view_trans.hh"
#include "config.hh"
#include "assets.hh"
#include "log.hh"

InstrumentGraph::InstrumentGraph(Game &game, Audio& audio, Song const& song, input::DevicePtr dev):
  m_game(game),
  m_audio(audio), m_song(song),
  m_dev(dev),
  m_cx(0.0, 0.2), m_width(0.5, 0.4),
  m_menu(),
  m_tracks(instrument::tracks(dev->type)),
  m_button(findFile("button.svg")),
  m_arrow_up(findFile("arrow_button_up.svg")),
  m_arrow_down(findFile("arrow_button_down.svg")),
  m_arrow_left(findFile("arrow_button_left.svg")),
  m_arrow_right(findFile("arrow_button_right.svg")),
  m_text(findFile("sing_timetxt.svg"), config["graphic/text_lod"].f()),
  m_selectedTrack(),
  m_selectedDifficulty(0),
  m_rejoin(false),
  m_leftymode(false),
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

void InstrumentGraph::setupJoinMenu() {
	m_menu.clear();
	updateJoinMenu();
	m_menu.add(MenuOption(_("Ready!"), _("Start performing!")));
	if (getGraphType() != input::DevType::DRUMS) {
		ConfigItem::OptionList names;
		for (auto const& track: m_tracks->entries()) names.emplace_back(std::string(track.name));
		m_selectedTrack = ConfigItem(std::move(names));
		m_selectedTrack.select(static_cast<unsigned short>(m_tracks->index()));
		m_menu.add(MenuOption("", _("Select track"))).changer(m_selectedTrack);
		m_menu.back().setDynamicName(m_trackOpt);
	}
	ConfigItem::OptionList levels;
	unsigned short selected = 0;
	for (int level: m_tracks->levels()) {
		if (level == currentLevel()) selected = static_cast<unsigned short>(levels.size());
		levels.push_back(std::to_string(level));
	}
	if (levels.empty()) throw std::runtime_error("No difficulty levels found for track " + std::string(m_tracks->current()));
	m_selectedDifficulty = ConfigItem(std::move(levels));
	m_selectedDifficulty.select(selected);
	m_menu.add(MenuOption("", _("Select difficulty"))).changer(m_selectedDifficulty);
	m_menu.back().setDynamicName(m_difficultyOpt);
	if (getGraphType() != input::DevType::DANCEPAD) {
		m_menu.add(MenuOption(_("Lefty-mode"), "")).changer(m_leftymode);
		m_menu.back().setDynamicComment(m_leftyOpt);
	}
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
}

void InstrumentGraph::updateJoinMenu() {
	m_trackOpt = getTrack();
	m_difficultyOpt = getDifficultyString();
	if (getGraphType() != input::DevType::DANCEPAD)
		m_leftyOpt = _("Toggle lefty-mode") + "\n (" + (m_leftymode.b() ? _("ON") : _("OFF")) + ")";
}

void InstrumentGraph::adjustSelection() {
	auto change = m_tracks->change(m_selectedTrack.getSelection(), m_selectedDifficulty.getSelection(), currentLevel(), m_rejoin.b());
	using instrument::Choice;
	switch (change.choice) {
		case Choice::Track: setTrack(m_selectedTrack.so()); break;
		case Choice::Level: selectLevel(change.level); break;
		case Choice::Rejoin:
			unjoin();
			resetPerformance();
			setupJoinMenu();
			m_dev->pushEvent(input::Event());
			break;
		case Choice::Keep: break;
	}
	updateJoinMenu();
}

void InstrumentGraph::setupPauseMenu() {
	m_menu.clear();
	m_menu.add(MenuOption(_("Resume"), _("Back to performing!")));
	if (canSaveReport()) m_menu.add(MenuOption(_("Save for a bug report"), _("Save this game so that it\ncan be attached to a bug report"))).call([this] { saveReport(); });
	m_menu.add(MenuOption(_("Rejoin"), _("Change selections"))).changer(m_rejoin);
	m_menu.add(MenuOption(_("Restart"), _("Start the song\nfrom the beginning"))).screen("Sing");
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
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
	if (forcestate == 1) { m_menu.open(); return; }
	else if (forcestate == 0) { m_menu.close(); return; }
	m_menu.toggle();
}


instrument::Route InstrumentGraph::route(input::Event const& event, double time) {
	return m_player.route({getGraphType(), isKeyboard(), m_leftymode.b(), menuOpen(), event.source.type,
		event.nav, to_underlying(event.button.id), event.value}, time);
}

void InstrumentGraph::applyMenu(instrument::Route const& route) {
	using instrument::Action;
	switch (route.action) {
		case Action::Open: m_menu.open(); break;
		case Action::Close: m_menu.close(); break;
		case Action::Previous: m_menu.move(-1); break;
		case Action::Next: m_menu.move(1); break;
		case Action::Increase: m_menu.action(m_game, 1); break;
		case Action::Decrease: m_menu.action(m_game, -1); break;
		case Action::Idle: break;
	}
	if (route.fret_action) m_menu.action(m_game, route.fret_action);
}

void InstrumentGraph::drawMenu() {
	auto& window = m_game.getWindow();
	ViewTrans view(window, static_cast<float>(m_cx.get()), 0.0f, 0.75f);  // Apply a per-player local perspective
	if (m_menu.empty()) return;
	Dimensions dimensions(1.0f); // FIXME: bogus aspect ratio (is this fixable?)
	if (getGraphType() == input::DevType::DANCEPAD) dimensions.screenTop().middle().stretch(static_cast<float>(m_width.get()), 1.0);
	else dimensions.screenBottom().middle().fixedWidth(static_cast<float>(std::min(m_width.get(), 0.5)));
	ThemeInstrumentMenu& th = *m_menuTheme;
	th.back_h.dimensions.fixedHeight(0.08f);
	m_arrow_up.dimensions.stretch(0.05f, 0.05f);
	m_arrow_down.dimensions.stretch(0.05f, 0.05f);
	m_arrow_left.dimensions.stretch(0.05f, 0.05f);
	m_arrow_right.dimensions.stretch(0.05f, 0.05f);
	const auto cur = &m_menu.current();
	float w = m_menu.dimensions.w();
	auto layout = instrument::menu(getGraphType(), isKeyboard(), m_leftymode.b(), w, m_width.get(),
		th.option_selected.h(), m_menu.getOptions().size());
	Transform trans(window, glmath::scale(layout.scale));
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
	for (auto it = m_menu.begin(); it != m_menu.end(); ++it, ++i) {
		auto menutext = it->getName();
		auto& text = cur == &*it ? th.option_selected : th.getCachedOption(menutext);
		if (cur == &*it) {
			bool up = layout.up_down && i > 0;
			bool down = layout.up_down && i + 1 < m_menu.getOptions().size();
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
		ColorTrans c(window, Color::alpha(it->isActive() ? 1.0f : 0.5f));
		text.dimensions.middle(layout.text).center(layout.y);
		text.draw(window, menutext);
		layout.advance(text.w());
	}
	// Draw comment text
	if (cur->getComment() != "") {
		//th.comment_bg.dimensions.middle().screenBottom(-0.2);
		//th.comment_bg.draw();
		th.comment.dimensions.middle().screenBottom(-0.12f);
		th.comment.draw(window, cur->getComment());
	}
	// Save the calculated menu dimensions
	m_menu.dimensions.stretch(layout.widest, layout.height);
}

void InstrumentGraph::drawPopups() {
	for (auto it = m_popups.begin(); it != m_popups.end(); ) {
		if (!it->draw(m_game.getWindow())) {
			it = m_popups.erase(it);
			continue;
		}
		++it;
	}
}

void InstrumentGraph::handleCountdown(double time, double firstNote) {
	auto message = m_player.count(time, firstNote);
	if (!message.empty())
		m_popups.emplace_back(std::string(message), Color(0.0f, 0.0f, 1.0f), 2.0, m_popupText.get());
}

void InstrumentGraph::unjoin() {
	m_player = instrument::participate(getNaN());
	m_rejoin.b() = false;
}

void InstrumentGraph::writeReport(recording::Recorder const& recorder, fs::path const& notesFile,
	recording::Options options, std::vector<recording::Chart> const& charts, std::vector<recording::Stop> const& stops) {
	try {
		options.source = m_dev->source.type;
		options.delay = config["audio/controller_delay"].f();
		auto root = PathCache::getDataDir().u8string();
		auto notes = notesFile.u8string();
		auto name = options.instrument == recording::Instrument::Dance
			? recorder.save(assets::bytes(root), assets::bytes(notes), VERSION, options, {charts.data(), charts.size()}, {stops.data(), stops.size()})
			: recorder.save_band(assets::bytes(root), assets::bytes(notes), VERSION, options, m_song.instrumentTracks);
		auto file = assets::path({name.data(), name.size()});
		SpdLogger::notice(LogSystem::INSTRUMENTS, "Game report saved, path={}", file);
		m_game.flashMessage(_("Saved for a bug report:") + std::string("\n") + file.filename().string());
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::INSTRUMENTS, "Cannot save the game report: {}", e.what());
		m_game.flashMessage(_("Could not save the game for a bug report"));
	}
}
