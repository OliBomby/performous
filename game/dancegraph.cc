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
	const std::string diffv[] = { "Beginner", "Easy", "Medium", "Hard", "Challenge" };

	std::string getRank(double error) {
		double ac = DanceEngine::accuracy(error);
		if (error < 0.0) {
			if (ac > .90) return _("Perfect!");
			if (ac > .80) return _("Excellent!-");
			if (ac > .70) return _("Great!-");
			if (ac > .60) return _(" Good!- ");
			if (ac > .40) return _("  OK!-  ");
			if (ac > .20) return _("Late!-");
			return _("Way off!");
		} else {
			if (ac > .90) return _("Perfect!");
			if (ac > .80) return _("-Excellent!");
			if (ac > .70) return _("-Great!");
			if (ac > .60) return _(" -Good! ");
			if (ac > .40) return _("  -OK!  ");
			if (ac > .20) return _("-Early!");
			return _("Way off!");
		}
	}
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
	// Initialize some arrays
	for (size_t i = 0; i < max_panels; i++) {
		m_pressed_anim[i] = AnimValue(0.0, 4.0);
	}

	if(m_song.danceTracks.empty())
		throw std::runtime_error("Could not find any dance tracks.");
	changeTrack(0); // Get an initial game mode and notes for it
	setupJoinMenu(); // Finally setup the menu
}


void DanceGraph::setupJoinMenu() {
	m_menu.clear();
	updateJoinMenu();
	// Populate root menu
	m_menu.add(MenuOption(_("Ready!"), _("Start performing!")));
	{ // Create track selector
		ConfigItem::OptionList ol;
		unsigned short i = 0, cur = 0;
		// Add tracks to option list
		for (auto it = m_song.danceTracks.begin(); it != m_song.danceTracks.end(); ++it, ++i) {
			ol.push_back(it->first);
			if (m_gamingMode == it->first) cur = i; // Find the index of current track
		}
		m_selectedTrack = ConfigItem(ol); // Create a ConfigItem from the option list
		m_selectedTrack.select(cur); // Set the selection to current level
		m_menu.add(MenuOption("", _("Select track"))).changer(m_selectedTrack); // MenuOption that cycles the options
		m_menu.back().setDynamicName(m_trackOpt); // Set the title to be dynamic
	}
	{ // Create difficulty opt
		ConfigItem::OptionList ol;
		unsigned short i = 0, cur = 0;
		// Add difficulties to the option list
		for (auto level = 0; level < to_underlying(DanceDifficulty::COUNT); ++level) {
			if (difficulty(DanceDifficulty(level), true)) {
				ol.push_back(std::to_string(level));
				if (DanceDifficulty(level) == m_level) cur = i;
				++i;
			}
		}
		m_selectedDifficulty = ConfigItem(ol); // Create a ConfigItem from the option list
		m_selectedDifficulty.select(cur); // Set the selection to current level
		m_menu.add(MenuOption("", _("Select difficulty"))).changer(m_selectedDifficulty); // MenuOption that cycles the options
		m_menu.back().setDynamicName(m_difficultyOpt); // Set the title to be dynamic
	}
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
}

void DanceGraph::updateJoinMenu() {
	m_trackOpt = getTrack();
	m_difficultyOpt = getDifficultyString();
}

/// Attempt to select next/previous game mode
void DanceGraph::changeTrack(int direction) {
	// Cycling
	if (direction == 0) {
		m_curTrackIt = m_song.danceTracks.find("dance-single");
		if (m_curTrackIt == m_song.danceTracks.end())
			m_curTrackIt = m_song.danceTracks.begin();
	} else if (direction > 0) {
		++m_curTrackIt;
		if (m_curTrackIt == m_song.danceTracks.end()) m_curTrackIt = m_song.danceTracks.begin();
	} else if (direction < 0) {
		if (m_curTrackIt == m_song.danceTracks.begin()) m_curTrackIt = (--m_song.danceTracks.end());
		else --m_curTrackIt;
	}
	finalizeTrackChange();
}

/// Attempt to select a specific game mode
void DanceGraph::setTrack(const std::string& track) {
	auto it = m_song.danceTracks.find(track);
	if (it == m_song.danceTracks.end()) return;
	m_curTrackIt = it;
	finalizeTrackChange();
}

void DanceGraph::finalizeTrackChange() {
	// Determine how many arrow lines are needed
	m_gamingMode = m_curTrackIt->first;
	m_layout = dance::layout(m_gamingMode);
	m_pads = m_layout.panels;
	if (m_pads == 0) throw std::runtime_error("Unknown track " + m_gamingMode);

	changeDifficulty(0); // Construct new notes
	setupJoinMenu();
	m_menu.select(1); // Restore selection to the track item
}

/// Get the track string
std::string DanceGraph::getTrack() const {
	return _(m_gamingMode.c_str());
}

/// Get the difficulty as displayable string
std::string DanceGraph::getDifficultyString() const {
	return _(diffv[to_underlying(m_level)].c_str());
}

/// Get a string id for track and difficulty
std::string DanceGraph::getModeId() const {
	return m_gamingMode + " - " + diffv[to_underlying(m_level)] + (isKeyboard() ? " (kbd)" : "");
}

/// Attempt to change the difficulty by a step
void DanceGraph::changeDifficulty(int delta) {
	int newLevel = to_underlying(m_level) + delta;
	if(newLevel >= to_underlying(DanceDifficulty::COUNT) || newLevel < 0) return; // Out of bounds
	auto it = m_song.danceTracks.find(m_gamingMode);
	if(it->second.find((DanceDifficulty)newLevel) != it->second.end())
		difficulty((DanceDifficulty)newLevel);
	else
		changeDifficulty(delta + (delta < 0 ? -1 : 1));
}

/// Select a difficulty and construct steps and score normalizer for it
bool DanceGraph::difficulty(DanceDifficulty level, bool check_only) {
	// TODO: error handling
	DanceDifficultyMap const& ddm = m_song.danceTracks.find(m_gamingMode)->second;
	if (ddm.find(level) == ddm.end()) return false;	else if (check_only) return true;
	m_engine.setNotes(ddm.find(level)->second.notes);
	m_hitAnimation.assign(m_engine.notes().size(), AnimValue(0.0, 5.0));
	m_level = level;
	m_recorder.chart(m_gamingMode, static_cast<unsigned>(to_underlying(level)));
	updateJoinMenu();
	return true;
}

/// Handles input and some logic
void DanceGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	m_recorder.frame(time);
	m_engine.settings.missPenalty = config["game/instrument_miss_penalty"].b();
	time = m_engine.beginFrame(time);
	bool difficulty_changed = false;
	// Handle all events
	for (input::Event ev; m_dev->getEvent(ev); ) {
		m_dead = 0; // Keep alive
		// Menu keys
		if (menuOpen() && ev.value != 0.0) {
			if (ev.nav == input::NavButton::START || ev.nav == input::NavButton::CANCEL) m_menu.close();
			else if (ev.nav == input::NavButton::RIGHT) m_menu.action(m_game, 1);
			else if (ev.nav == input::NavButton::LEFT) m_menu.action(m_game, -1);
			else if (ev.nav == input::NavButton::UP) m_menu.move(-1);
			else if (ev.nav == input::NavButton::DOWN) m_menu.move(1);
			difficulty_changed = true;
			// See if anything changed
			if (m_selectedTrack.so() != m_gamingMode) setTrack(m_selectedTrack.so());
			else if (std::stoi(m_selectedDifficulty.so()) != to_underlying(m_level))
				difficulty(DanceDifficulty(std::stoi(m_selectedDifficulty.so())));
			else if (m_rejoin.b()) { unjoin(); m_engine.resetScore(); m_recorder.rejoin(); setupJoinMenu(); m_dev->pushEvent(input::Event()); /* FIXME: HACK? */ }
			// Sync dynamic stuff
			updateJoinMenu();
			continue;  // Menu navigation must not also hit notes or mines
		// Open Menu
		} else if (!menuOpen() && ev.value != 0.0) {
			if (ev.nav == input::NavButton::CANCEL || ev.nav == input::NavButton::START) m_menu.open();
		}
		auto buttonId = to_underlying(ev.button.id);
		if (static_cast<unsigned>(buttonId) < max_panels) {
			// Gaming controls
			m_recorder.input(buttonId, ev.value, 0.0);
			m_engine.input(time, static_cast<unsigned>(buttonId), ev.value != 0.0);
			if (ev.value == 0.0) m_pressed_anim[buttonId].setTarget(0.0);
			else m_pressed_anim[buttonId].setValue(1.0);
		}
	}

	// Countdown to start
	double const notesBegin = m_engine.getNotesBeginTime();
	handleCountdown(time, time < notesBegin ? notesBegin : m_jointime+1);

	m_engine.update(time);
	if (difficulty_changed) m_dead = 0; // if difficulty is changed, m_dead would get incorrect
	m_recorder.state(m_engine.score(), m_engine.streak(), m_engine.longestStreak(), 0.0);
}

void DanceGraph::onStop() {
	m_popups.push_back(Popup(_("STOP!"),  Color(1.0f, 0.8f, 0.0f), 2.0f, m_popupText.get()));
}

void DanceGraph::onBigStreak(int streak) {
	m_popups.push_back(Popup(std::to_string(unsigned(streak)) + "\n" + _("Streak!"),
	  Color(1.0f, 0.0f, 0.0f), 1.0f, m_popupText.get()));
}

void DanceGraph::onNotePassed(double time) {
	if (!joining(time)) ++m_dead;  // Increment dead counter (but not while joining)
}

void DanceGraph::saveReport() {
	nlohmann::json charts = nlohmann::json::array();
	for (auto const& c: m_recorder.charts()) {
		auto const& track = m_song.danceTracks.at(c.track).at(DanceDifficulty(c.level));
		charts.push_back({{"track", c.track}, {"difficulty", diffv[c.level]}, {"level", c.level}, {"notes", danceChartToJson(track)}});
	}
	nlohmann::json report = reportBase(m_song.filename);
	report["song"]["stops"] = stopsToJson(m_song.stops);
	report["players"] = {{
		{"instrument", "dance"},
		{"device", reportDevice()},
		{"settings", {
			{"audio/controller_delay", config["audio/controller_delay"].f()},
			{"game/instrument_miss_penalty", config["game/instrument_miss_penalty"].b()},
		}},
		{"charts", charts},
		{"events", m_recorder.entries()},
	}};
	writeReport(report);
}

namespace {
	const float arrowSize = 0.4f; // Half width of an arrow
	const float one_arrow_tex_w = 1.0f / 8.0f; // Width of a single arrow in texture coordinates

	/// Create a symmetric vertex pair for arrow drawing
	void vertexPair(glutil::VertexArray& va, float arrow_i, float y, float ty) {
		if (arrow_i < 0.0f) {
			// Single thing in a texture (e.g. mine)
			va.texCoord(0.0f, ty).vertex(-arrowSize, y);
			va.texCoord(1.0f, ty).vertex(arrowSize, y);
		} else {
			// Arrow from a texture atlas
			va.texCoord(arrow_i * one_arrow_tex_w, ty).vertex(-arrowSize, y);
			va.texCoord((arrow_i+1.0f) * one_arrow_tex_w, ty).vertex(arrowSize, y);
		}
	}
}

/// Draw a dance pad icon using the given texture
void DanceGraph::drawArrow(float arrow_i, Texture& tex, float ty1, float ty2) {
	glActiveTexture(GL_TEXTURE0);
	glBindTexture(tex.type(), tex.id());
	glutil::VertexArray va;
	vertexPair(va, arrow_i, -arrowSize, ty1);
	vertexPair(va, arrow_i,  arrowSize, ty2);
	va.draw();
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
				float l = static_cast<float>(m_pressed_anim[arrow_i].get());
				m_uniforms.hitAnim = l;
				m_uniforms.position = glmath::vec2(m_layout.x[arrow_i], m_layout.cursor);
				glBufferSubData(GL_UNIFORM_BUFFER, m_uniforms.offset(), m_uniforms.size(), &m_uniforms);
				drawArrow(static_cast<float>(arrow_i), m_arrows_cursor);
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
	glutil::VertexArray va;
	dance::beats(time, {m_song.beats.data(), m_song.beats.size()}, m_beats);
	for (auto const& beat: m_beats) {
		glmath::vec4 c(1.0f, 1.0f, 1.0f, beat.alpha);
		va.color(c).normal(0.0f, 1.0f, 0.0f).texCoord(0.0f, beat.texture).vertex(-m_layout.width, beat.y);
		va.color(c).normal(0.0f, 1.0f, 0.0f).texCoord(1.0f, beat.texture).vertex(m_layout.width, beat.y);
	}
	va.draw();
}

/// Draws a single note (or hold)
void DanceGraph::drawNote(dance::Step const& note, dance::Arrow const& arrow, double time) {
	auto& window = m_game.getWindow();
		float arrow_i = static_cast<float>(note.panel);
	bool mine = note.mine;
	auto& hitAnim = m_hitAnimation[arrow.index];
	if (arrow.glow && hitAnim.getTarget() == 0.0) {
		if (mine) hitAnim.setRate(1.0);
		hitAnim.setTarget(1.0, false);
	}
	double glow = hitAnim.get();

	{
		UseShader us(getShader(window, "dancenote"));
		m_uniforms.hitAnim = static_cast<float>(glow);
		m_uniforms.clock = static_cast<float>(time);
		m_uniforms.scale = m_layout.scale;

		m_uniforms.noteType = arrow.kind;
		m_uniforms.position = glmath::vec2(arrow.x, arrow.y);
		glBufferSubData(GL_UNIFORM_BUFFER, m_uniforms.offset(), m_uniforms.size(), &m_uniforms);
		if (arrow.kind == 2) {
			// Draw begin
			drawArrow(arrow_i, m_arrows_hold, 0.0f, 1.0f/3.0f);
			if (arrow.length > 0) {
				glActiveTexture(GL_TEXTURE0);
				glBindTexture(m_arrows_hold.type(), m_arrows_hold.id());
				glutil::VertexArray va;
				// Middle
				vertexPair(va, arrow_i, arrowSize, 1.0f/3.0f);
				vertexPair(va, arrow_i, arrow.middle, 2.0f/3.0f);
				vertexPair(va, arrow_i, arrow.length, 1.0f);
				va.draw();
			}
		} else {
			drawArrow((mine ? -1 : arrow_i), (mine ? m_mine : m_arrows));
		}
	}

	// Draw a text telling how well we hit
	double alpha = 1.0 - glow;
	if (!mine && note.hit) {
		std::string text;
		if (arrow.holding) { // Is being held down and is a hold note
			text = "HOLD";
			alpha = glow = 1.0;
		} else if (glow > 0.0) { // Released already, display rank
			text = note.score ? getRank(note.error) : "FAIL!";
		}
		if (!text.empty()) {
			auto& window = m_game.getWindow();
			double sc = m_layout.scale * 0.6 * arrowSize * (3.0 + glow);
			Transform trans(window, glmath::translate(glmath::vec3(0.0f, 0.0f, 0.5f * static_cast<float>(glow)))); // Slightly elevated
			ColorTrans c(window, Color::alpha(static_cast<float>(std::sqrt(alpha))));
			m_popupText->render(_(text));
			m_popupText->dimensions().middle(arrow.x).center(m_layout.cursor).stretch(static_cast<float>(sc), static_cast<float>(sc/2.0));
			m_popupText->draw(window);
		}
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
