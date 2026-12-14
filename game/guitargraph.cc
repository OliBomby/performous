#include "guitargraph.hh"

#include "configuration.hh"
#include "fs.hh"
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
	const float future = GuitarEngine::future;
	const float drumfill_min_rate = GuitarEngine::drumfill_min_rate;

	Color toColor(instrument::Tint tint) {
		auto const& c = tint.channels;
		return Color(c[0], c[1], c[2], c[3]);
	}

	void drawStrip(rust::Vec<textures::Vertex> const& vertices) {
		glutil::VertexArray::drawVertices(GL_TRIANGLE_STRIP, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}

	void drawQuads(rust::Vec<textures::Vertex> const& vertices) {
		for (std::size_t i = 0; i + 4 <= vertices.size(); i += 4)
			glutil::VertexArray::drawVertices(GL_TRIANGLE_STRIP, vertices.data() + i, 4);
	}
}

void GuitarGraph::initGuitar() {
	// Copy all tracks of guitar types (not DRUMS and not KEYBOARD) to m_instrumentTracks
	for (auto const& elem: m_song.instrumentTracks) {
		std::string index = elem.first;
		if (index != TrackName::DRUMS &&
			index != TrackName::DRUMS_SNARE &&
			index != TrackName::DRUMS_CYMBALS &&
			index != TrackName::DRUMS_TOMS &&
			index != TrackName::KEYBOARD)  {
				m_instrumentTracks[index] = &elem.second;
			}
	}
	if (m_instrumentTracks.empty()) throw std::logic_error("No guitar tracks found");

	// Adding fail samples
	m_samples.push_back("guitar fail1");
	m_samples.push_back("guitar fail2");
	m_samples.push_back("guitar fail3");
	m_samples.push_back("guitar fail4");
	m_samples.push_back("guitar fail5");
	m_samples.push_back("guitar fail6");
}

void GuitarGraph::initDrums() {
	// Copy all tracks of drum type to m_instrumentTracks
	for (auto const& elem: m_song.instrumentTracks) {
		std::string index = elem.first;
		if (index == TrackName::DRUMS ||
			index == TrackName::DRUMS_SNARE ||
			index == TrackName::DRUMS_CYMBALS ||
			index == TrackName::DRUMS_TOMS ) {
				m_instrumentTracks[index] = &elem.second;
			}
	}
	if (m_instrumentTracks.empty()) throw std::logic_error("No drum tracks found");

	// Adding fail samples
	m_samples.push_back("drum bass");
	m_samples.push_back("drum snare");
	m_samples.push_back("drum hi-hat");
	m_samples.push_back("drum tom1");
	m_samples.push_back("drum cymbal");
	//m_samples.push_back("drum tom2");
}

GuitarGraph::GuitarGraph(Game &game, Audio& audio, Song const& song, input::DevicePtr dev, int number):
  InstrumentGraph(game, audio, song, dev),
  m_tail(findFile("tail.svg")),
  m_tail_glow(findFile("tail_glow.svg")),
  m_tail_drumfill(findFile("tail_drumfill.svg")),
  m_flame(findFile("flame.svg")),
  m_flame_godmode(findFile("flame_godmode.svg")),
  m_tap(findFile("tap.svg")),
  m_neckglow(findFile("neck_glow.svg")),
  m_drums(dev->type == input::DevType::DRUMS),
  m_track_index(m_instrumentTracks.end()),
  m_engine(*this, m_drums, config["game/drum_promode"].b(), song.hasBRE)
{
	if(m_drums) {
		initDrums();
	} else {
		initGuitar();
	}
	// Load 3D fret objects
	m_fretObj.load(findFile("fret.obj"));
	m_tappableObj.load(findFile("fret_tap.obj"));
	// Score calculator (TODO a better one)
	m_scoreText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_streakText = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_pads = 5;
	m_track_index = m_instrumentTracks.begin();
	while (number--)
		if (++m_track_index == m_instrumentTracks.end()) m_track_index = m_instrumentTracks.begin();
	// Pick a nice default difficulty (note: the execution of || stops when true is returned)
	difficulty(Difficulty::EASY) ||
	difficulty(Difficulty::SUPAEASY) ||
	difficulty(Difficulty::MEDIUM) ||
	difficulty(Difficulty::AMAZING) ||
	(difficultyAuto(), true);
	updateNeck();
	setupJoinMenu();
}

void GuitarGraph::setupJoinMenuDifficulty() {
	ConfigItem::OptionList ol;
	unsigned short cur = 0;
	// Add difficulties to the option list
	auto maxLevel = to_underlying(Difficulty::COUNT);
	for (int level = 0; level < maxLevel; ++level) {
		if (difficulty(Difficulty(level), true)) {
			ol.push_back(std::to_string(level));
			if (Difficulty(level) == this->level()) cur = static_cast<unsigned short>(ol.size()-1u);
		}
	}
	m_selectedDifficulty = ConfigItem(ol); // Create a ConfigItem from the option list
	m_selectedDifficulty.select(cur); // Set the selection to current level
	m_menu.add(MenuOption("", _("Select difficulty"))).changer(m_selectedDifficulty); // MenuOption that cycles the options
	m_menu.back().setDynamicName(m_difficultyOpt); // Set the title to be dynamic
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

void GuitarGraph::setupJoinMenuDrums() {
	setupJoinMenuDifficulty();
	m_menu.add(MenuOption(_("Lefty-mode"), "")).changer(m_leftymode);
	m_menu.back().setDynamicComment(m_leftyOpt);
}

void GuitarGraph::setupJoinMenuGuitar() {
	ConfigItem::OptionList ol;
	unsigned short cur = 0;
	// Add tracks to option list
	for (InstrumentTracksConstPtr::const_iterator it = m_instrumentTracks.begin(); it != m_instrumentTracks.end(); ++it) {
		ol.push_back(it->first);
		if (m_track_index->first == it->first) cur = static_cast<unsigned short>(ol.size() - 1); // Find the index of current track
	}
	m_selectedTrack = ConfigItem(ol); // Create a ConfigItem from the option list
	m_selectedTrack.select(cur); // Set the selection to current track
	m_menu.add(MenuOption("", _("Select track"))).changer(m_selectedTrack); // MenuOption that cycles the options
	m_menu.back().setDynamicName(m_trackOpt); // Set the title to be dynamic
	setupJoinMenuDifficulty();
	m_menu.add(MenuOption(_("Lefty-mode"), "")).changer(m_leftymode);
	m_menu.back().setDynamicComment(m_leftyOpt);
}

void GuitarGraph::setupJoinMenu() {
	m_menu.clear();
	updateJoinMenu();
	// Populate root menu
	m_menu.add(MenuOption(_("Ready!"), _("Start performing!")));
	if(m_drums) {
		setupJoinMenuDrums();
	} else {
		setupJoinMenuGuitar();
	}
	m_menu.add(MenuOption(_("Quit"), _("Exit to song browser"))).screen("Songs");
}

void GuitarGraph::updateJoinMenu() {
	m_trackOpt = getTrack();
	m_difficultyOpt =  getDifficultyString();
	std::string s("\n (");
	std::string le = m_leftymode.b() ? _("ON") : _("OFF");
	m_leftyOpt = _("Toggle lefty-mode") + s + le + ")";
}

/// Load the appropriate neck texture
void GuitarGraph::updateNeck() {
	// TODO: Optimize with texture cache
	std::string index = m_track_index->first;
	if (index == TrackName::DRUMS) m_neck = std::make_unique<Texture>(findFile("drumneck.svg"));
	else if (index == TrackName::KEYBOARD) m_neck = std::make_unique<Texture>(findFile("guitarneck.svg"));
	else if (index == TrackName::BASS) m_neck = std::make_unique<Texture>(findFile("bassneck.svg"));
	else m_neck = std::make_unique<Texture>(findFile("guitarneck.svg"));
}

/// Cycle through the different tracks
void GuitarGraph::changeTrack(int dir) {
	if (dir >= 0) {
		if (++m_track_index == m_instrumentTracks.end()) m_track_index = m_instrumentTracks.begin();
	} else {
		if (m_track_index == m_instrumentTracks.begin()) m_track_index = m_instrumentTracks.end();
		--m_track_index;
	}
	difficultyAuto(true);
	updateNeck();
	setupJoinMenu();  // Reset menu as difficulties might have changed
	m_menu.select(1); // Restore selection to the track item
}

/// Set specific track
void GuitarGraph::setTrack(const std::string& track) {
	InstrumentTracksConstPtr::const_iterator it = m_instrumentTracks.find(track);
	if (it != m_instrumentTracks.end()) m_track_index = it;
	difficultyAuto(true);
	updateNeck();
	setupJoinMenu();  // Reset menu as difficulties might have changed
	m_menu.select(1); // Restore selection to the track item
}

/// Get the trackname string
std::string GuitarGraph::getTrack() const {
	return _(m_track_index->first.c_str());
}

/// Get the difficulty as displayable string
std::string GuitarGraph::getDifficultyString() const {
	return _(GuitarEngine::difficultyName(level()));
}

/// Get a string id for track and difficulty
std::string GuitarGraph::getModeId() const {
	return m_track_index->first + " - " + GuitarEngine::difficultyName(level());
}

/// Cycle through difficulties
void GuitarGraph::changeDifficulty(int dir) {
	auto maxLevel = to_underlying(Difficulty::COUNT);
	auto currentLevel = to_underlying(this->level());
	for (int level = ((int)this->level() + dir) % maxLevel; level != currentLevel;
	  level = (level+dir) % maxLevel)
		if (difficulty(Difficulty(level))) return;
}

/// Find an initial difficulty level to use
void GuitarGraph::difficultyAuto(bool tryKeep) {
	if (tryKeep && difficulty(Difficulty(level()))) return;
	auto maxLevel = to_underlying(Difficulty::COUNT);
	for (int level = 0; level < maxLevel; ++level) if (difficulty(Difficulty(level))) return;
	throw std::runtime_error("No difficulty levels found for track " + m_track_index->first);
}

/// Attempt to use a given difficulty level
bool GuitarGraph::difficulty(Difficulty level, bool check_only) {
	InstrumentTrack const& track = *m_track_index->second;
	// Check if the difficulty level is available
	if (!GuitarEngine::hasDifficulty(track, level)) return false;
	if (check_only) return true;
	if (!m_engine.setDifficulty(track, level)) return false;
	m_recorder.chart(m_track_index->first, static_cast<unsigned>(to_underlying(level)));
	return true;
}

/// Core engine
void GuitarGraph::engine() {
	double time = m_audio.getPosition();
	time -= config["audio/controller_delay"].f();
	doUpdates();
	m_recorder.frame(time);
	m_engine.settings = readSettings();
	m_engine.beginFrame(time);
	// Countdown to start
	double const notesBegin = m_engine.getNotesBeginTime();
	handleCountdown(time, time < notesBegin ? notesBegin : m_jointime+1);
	// Handle all events
	for (input::Event ev; m_dev->getEvent(ev); ) {
		// Lefty mode flip of buttons
		if (m_leftymode.b() && m_drums && ev.source.type != input::SourceType::MIDI) {
			unsigned layer = ev.button.layer(), num = ev.button.num();
			// Layers 0-1: reverse all but kick; layer 2: swap yellow and blue cymbals
			if ((layer < 2 && num >= 1 && num <= 4) || (layer == 2 && num >= 2 && num <= 3)) ev.button = input::Button(layer, 5 - num);
		}
		// Keypress anims
		{
			unsigned layer = ev.button.layer(), num = ev.button.num();
			// Guitar numbering hack
			if (!m_drums) {
				if (ev.button == input::ButtonId::GUITAR_PICK_DOWN || ev.button == input::ButtonId::GUITAR_PICK_UP) { layer = 0; num = 0; }
				else ++num;
			}
			// Update key pressed status
			if (layer < 8 && num < max_panels) {
				if (!m_drums && num > 0) { // Only guitar frets can be held
					m_engine.setPressed(num, static_cast<bool>(ev.value));
					m_recorder.pressed(num, m_engine.pressed(num));
				}
				if (ev.pressed()) m_effects->flash_button(num); // Hit flash
			}
		}
		m_dead = 0; // Keep alive
		// Menu keys
		if (menuOpen()) {
			// Check first regular keys
			if (ev.pressed()) {
				if (ev.nav == input::NavButton::START) m_menu.action(m_game);
				else if (ev.nav == input::NavButton::LEFT) m_menu.action(m_game, -1);
				else if (ev.nav == input::NavButton::UP) m_menu.move(-1);
				else if (ev.nav == input::NavButton::DOWN) m_menu.move(1);
				else if (ev.nav == input::NavButton::RIGHT) m_menu.action(m_game, 1);
				else if (ev.nav == input::NavButton::CANCEL) m_menu.close();
				if (!m_drums) {
					if (ev.button == input::ButtonId::GUITAR_GREEN) m_menu.action(m_game, -1);
					else if (ev.button == input::ButtonId::GUITAR_RED) m_menu.action(m_game, 1);
				}
			}
			// See if anything changed
			if (!m_drums && m_selectedTrack.so() != m_track_index->first) setTrack(m_selectedTrack.so());
			else if (std::stoi(m_selectedDifficulty.so()) != to_underlying(level()))
				difficulty(Difficulty(std::stoi(m_selectedDifficulty.so())));
			else if (m_rejoin.b()) { unjoin(); m_engine.resetScore(); m_recorder.rejoin(); setupJoinMenu(); m_dev->pushEvent(input::Event()); /* FIXME: HACK! */ }
			// Sync menu items & captions
			updateJoinMenu();
			break;

		// If the songs hasn't yet started, we want key presses to bring join menu back (not pause menu)
		} else if (time < -2 && ev.pressed() && ev.button != input::ButtonId::GUITAR_WHAMMY && ev.button != input::ButtonId::GUITAR_GODMODE) {
			setupJoinMenu();
			m_menu.open();
			break;
		// Handle Start/Select keypresses
		} else if (!isKeyboard()) {
			if (ev.button == input::ButtonId::GENERIC_CANCEL) ev.button = input::ButtonId::GUITAR_GODMODE; // Select = GodMode
			if (ev.button == input::ButtonId::GENERIC_START) { m_menu.open(); continue; }
		}

		// Disable gameplay when game is paused
		if (m_audio.isPaused()) continue;

		m_engine.input(time, ev);
		m_recorder.input(to_underlying(ev.button.id), ev.value, m_engine.whammy());
	}
	// Handle fret hold markers
	if (!m_drums) m_effects->hold_buttons(m_engine.core());
	m_engine.update(time);
	m_recorder.state(m_engine.score(), m_engine.streak(), m_engine.longestStreak(), m_engine.starmeter());
}

void GuitarGraph::saveReport() {
	nlohmann::json charts = nlohmann::json::array();
	for (auto const& c: m_recorder.charts()) {
		auto it = m_instrumentTracks.find(c.track);
		if (it == m_instrumentTracks.end()) continue;
		charts.push_back({{"track", c.track}, {"difficulty", GuitarEngine::difficultyName(Difficulty(c.level))}, {"level", c.level}, {"notes", chartToJson(*it->second, GuitarEngine::basePitch(Difficulty(c.level)))}});
	}
	nlohmann::json report = reportBase(m_song.midifilename.empty() ? m_song.filename : m_song.midifilename);
	report["song"]["hasBRE"] = m_song.hasBRE;
	report["players"] = {{
		{"instrument", m_drums ? "drums" : "guitar"},
		{"device", reportDevice()},
		{"lefty", m_leftymode.b()},
		{"proMode", m_engine.proMode()},
		{"settings", {
			{"audio/controller_delay", config["audio/controller_delay"].f()},
			{"game/instrument_miss_penalty", config["game/instrument_miss_penalty"].b()},
			{"audio/miss_volume_kids", config["audio/miss_volume_kids"].ui()},
			{"audio/miss_volume_easy", config["audio/miss_volume_easy"].ui()},
			{"audio/miss_volume_medium", config["audio/miss_volume_medium"].ui()},
			{"audio/miss_volume_hard", config["audio/miss_volume_hard"].ui()},
			{"audio/miss_volume_expert", config["audio/miss_volume_expert"].ui()},
		}},
		{"charts", charts},
		{"events", m_recorder.entries()},
	}};
	writeReport(report);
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
	if (!joining(time)) ++m_dead;  // Increment dead counter (but not while joining)
}

void GuitarGraph::onMiss(int fret) {
	if (fret < 0) fret = static_cast<int>(std::rand());
	m_audio.playSample(m_samples[unsigned(fret) % m_samples.size()]);
}

void GuitarGraph::onFlame(unsigned fret) { m_effects->ignite(fret); }
void GuitarGraph::onDrumKick() { m_effects->kick(); }
void GuitarGraph::onErrorMeter(double error) { m_effects->timing(error); }

void GuitarGraph::drawNotes(double time) {
	glutil::UseDepthTest depthtest;
	auto const& drumfills = m_engine.drumfills();
	auto const dfIt = m_engine.drumfillIt();
	// Draw drum fills / Big Rock Endings
	bool drumfill = dfIt != drumfills.end() && dfIt->begin - time <= future;
	if (drumfill) {
		drawDrumfill(dfIt->begin - time, dfIt->end - time);
		// If it is a drum fill (not BRE), draw the final note
		if (m_drums && (!m_song.hasBRE || (dfIt != (--drumfills.end())))) {
			Color c(0.7f, 0.7f, 0.7f);
			if (m_engine.drumfillHits() >= drumfill_min_rate * (dfIt->end - dfIt->begin))
				c = toColor(m_engine.core().fret_tint(4, dfIt->end));
			drawNote(4, c, dfIt->end - time, dfIt->end - time, 0.0f, false, false, 0.0, 0.0);
		}
	}
	if (time != time) return;  // Check that time is not NaN

	m_engine.visible(time, m_visible);
	auto chords = m_engine.chords();
	for (auto const& note: m_visible) {
		auto const& chord = chords[note.chord];
		auto fret = note.fret;
		auto event = chord.event[fret];
		float glow = 0.0f;
		float whammy = 0.0f;
		if (event > 0) {
			glow = static_cast<float>(m_engine.glow(event));
			whammy = static_cast<float>(m_engine.whammy(event));
		}
		auto c = toColor(m_effects->note_color(m_engine.core(), fret, chord.begin, glow, joining(time)));
		auto& hitAnim = m_engine.hitAnimation(note.chord, fret);
		if (glow > 0.5f && note.end < 0.1f && hitAnim.get() == 0.0) hitAnim.setTarget(1.0);
		drawNote(fret, c, note.begin, note.end, whammy, note.tap, glow > 0.5f, hitAnim.get(), note.release);
	}
	m_effects->finish_glow(m_engine.core());
}

float GuitarGraph::neckWidth() const {
	return static_cast<float>(std::min(0.5, m_width.get()));
}

void GuitarGraph::drawNeckStuff(double time) {
	using namespace glmath;
	mat4 m = translate(vec3(0.0f, 0.5f * virtH(), 0.0f)) * rotate(g_angle, vec3(1.0f, 0.0f, 0.0f)) * scale(neckWidth() / 5.0f);
	// Do some jumping for drums
	if (m_drums) {
		float jump = m_effects->jump();
		if (jump != 0.0f) m = translate(vec3(0.0f, jump, 0.0f)) * m;
	}

	auto& window = m_game.getWindow();
	//Transform trans(m);
	ViewTrans trans(window, m);

	// Draw the neck
	{
		UseTexture tex(m_game.getWindow(), *m_neck);
		m_engine.core().neck_strip(time, {m_song.beats.data(), m_song.beats.size()}, m_vertices);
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
		m_effects->flames(fret, m_drums, m_leftymode.b(), m_vertices);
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
		using namespace glmath;
		ColorTrans c(window, glmath::diagonal(glmath::vec4(glow[0], glow[1], glow[2], glow[3])));
		m_neckglow.dimensions.screenBottom(0.0f).middle().fixedWidth(neckWidth());
		m_neckglow.draw(window);
	}

	drawInfo(time); // Go draw some texts and other interface stuff
	// Drawing changes game state (passed chords, notes under drum fills) and reads animated values
	m_recorder.draw(time);
}

/// Draws a single note
/// The times passed are normalized to [past, future]
void GuitarGraph::drawNote(unsigned fret, Color color, double tBeg, double tEnd, float whammy, bool tappable, bool hit, double hitAnim, double releaseTime) {
	auto& window = m_game.getWindow();
	float x = getFretX(fret);
	unsigned drumsKickButtonId = to_underlying(input::ButtonId::DRUMS_KICK);
	if (m_drums && fret == drumsKickButtonId) { // Bass drum? That's easy
		if (hit || hitAnim > 0) return;	// Hide it if it's hit
		color.a = instrument::fret_alpha(static_cast<float>(tBeg));
		{
			ColorTrans c(window, color);
			drawBar(tBeg, 0.015f);
		}
		return;
	}
	auto head = instrument::head(tBeg, tEnd, hit, hitAnim, releaseTime);
	color.a = head.alpha;
	if (head.sustain) {
		bool glow = hit || hitAnim > 0.0;
		UseTexture tblock(window, glow ? m_tail_glow : m_tail);
		instrument::tail(head, glow, m_audio.getPosition(), whammy, m_strip);
		// Share the original RNG sequence with the controller and menu.
		for (auto& row: m_strip) if (row.shake) {
			for (auto& v: row.noise) v = float(std::rand()) / float(RAND_MAX) - 0.5f;
		}
		instrument::tail_strip(x, {m_strip.data(), m_strip.size()}, {{color.r, color.g, color.b, color.a}}, whammy, m_vertices);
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
	if (tappable) {
		float l = std::max(0.3f, static_cast<float>(m_engine.correctness()));
		float s = static_cast<float>(1.0f - hitAnim);
		ColorTrans c(window, Color(l, l, l, s));
		m_tappableObj.draw(window, x, head.cap, 0.0f, s);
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
		using namespace glmath;
		Transform trans(window, translate(vec3(0.0f, 0.0f, -0.5f)));  // Add some depth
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
