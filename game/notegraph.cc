#include "notegraph.hh"

#include "configuration.hh"
#include "database.hh"
#include "player.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

Dimensions dimensions; // Make a public member variable

NoteGraph::NoteGraph(VocalTrack const& vocal, NoteGraphScalerPtr const& scaler):
  m_vocal(vocal),
  m_notelines(findFile("notelines.svg")), m_wave(findFile("wave.svg")),
  m_star(findFile("star.svg")), m_star_hl(findFile("star_glow.svg")),
  m_notebar(findFile("notebar.svg")), m_notebar_hl(findFile("notebar_hi.svg")),
  m_notebarfs(findFile("notebarfs.svg")), m_notebarfs_hl(findFile("notebarfs_hi.svg")),
  m_notebargold(findFile("notebargold.svg")), m_notebargold_hl(findFile("notebargold_hi.svg")),
  m_notealpha(0.0f), m_nlTop(0.0, 4.0), m_nlBottom(0.0, 4.0), m_time(), m_scaler(scaler)
{
	dimensions.stretch(1.0f, 0.5f); // Initial dimensions, probably overridden from somewhere
	m_nlTop.setTarget(m_vocal.noteMax, true);
	m_nlBottom.setTarget(m_vocal.noteMin, true);
	for (auto const& n: m_vocal.notes) n.stars.clear(); // Reset stars
	reset();

	m_scaler->initialize(vocal);
}

void NoteGraph::reset() {
	m_songit = m_vocal.notes.begin();
}

namespace {
	void drawNotebar(Window& window, Texture const& texture, notegraph::Bar const& bar) {
		glutil::VertexArray va;
		UseTexture tblock(window, texture);
		for (auto const& p: bar.vertices) va.texCoord(p.u, p.v).vertex(p.x, p.y);
		va.draw();
	}
}

const float baseLine = -0.2f;
const float pixUnit = 0.2f;

void NoteGraph::draw(Window& window, double time, Database const& database, Position position) {
	if (time < m_time) reset();
	m_time = time;
	// Update m_songit (which note to start the rendering from)
	while (m_songit != m_vocal.notes.end() && (m_songit->type == Note::Type::SLEEP || m_songit->end < time - (baseLine + 0.5f) / pixUnit)) ++m_songit;

	// Automatically zooming notelines
	{
		const auto dimensions = m_scaler->calculate(m_vocal, m_songit, time);

		if (dimensions.min2 <= dimensions.max2) {
			m_nlTop.setRange(dimensions.max2, dimensions.max1);
			m_nlBottom.setRange(dimensions.min1, dimensions.min2);
		}
	}
	switch(position) {
		case NoteGraph::Position::FULLSCREEN:
			dimensions.stretch(1.0f, 0.50f).center();
			break;
		case NoteGraph::Position::TOP:
			dimensions.stretch(1.0f, 0.32f).bottom(0.0f);
			break;
		case NoteGraph::Position::BOTTOM:
			dimensions.stretch(1.0f, 0.32f).top(0.0f);
			break;
		case NoteGraph::Position::LEFT:
			dimensions.stretch(0.50f, 0.50f).center().left(-0.5f);
			break;
		case NoteGraph::Position::RIGHT:
			dimensions.stretch(0.50f, 0.50f).center().right();
			break;
	}
	auto top = m_nlTop.get();
	auto bottom = m_nlBottom.get();
	m_view = notegraph::project(time, top, bottom, dimensions.h(), dimensions.xc(), dimensions.yc());

	// Fading notelines handing
	if (m_songit == m_vocal.notes.end() || m_songit->begin > m_time + 3.0) m_notealpha -= 0.02f;
	else if (m_notealpha < 1.0f) m_notealpha += 0.02f;
	if (m_notealpha <= 0.0f) { m_notealpha = 0.0f; return; }

	ColorTrans c(window, Color::alpha(m_notealpha));

	drawNotes(window);
	if (config["game/pitch"].b())
		drawWaves(window, database);

	// Draw a star for well sung notes
	for (auto it = m_songit; it != m_vocal.notes.end() && it->begin < m_time - (baseLine - 0.5f) / pixUnit; ++it) {
		float player_star_offset = 0;
		for (std::vector<Color>::const_iterator it_col = it->stars.begin(); it_col != it->stars.end(); ++it_col) {
			auto const& note = m_scaler->notes[static_cast<size_t>(it - m_vocal.notes.begin())];
			auto star = m_view.star(note, player_star_offset, position == Position::TOP || position == Position::BOTTOM);
			float zoom = star.zoom;
			using namespace glmath;
			Transform trans(window, translate(vec3(star.x, star.y, 0.0f)) * rotate(star.rotation, vec3(0.0f, 0.0f, 1.0f)));
			{
				ColorTrans c(window, Color(it_col->r, it_col->g, it_col->b, it_col->a));
				m_star_hl.draw(window, Dimensions().stretch(zoom*1.2f, zoom*1.2f).center().middle(), TexCoords());
			}
			m_star.draw(window, Dimensions().stretch(zoom, zoom).center().middle(), TexCoords());
			player_star_offset += 0.8f;
		}
	}
}

void NoteGraph::drawNotes(Window& window) {
	// Draw note lines
	m_notelines.draw(window, Dimensions().stretch(dimensions.w(), (m_view.max - m_view.min - 13) * m_view.unit).middle(dimensions.xc()).center(dimensions.yc()), TexCoords(0.0f, (-m_view.min - 7.0f) / 12.0f, 1.0f, (-m_view.max + 6.0f) / 12.0f));

	// Draw notes
	for (auto it = m_songit; it != m_vocal.notes.end() && it->begin < m_time - (baseLine - 0.5f) / pixUnit; ++it) {
		if (it->type == Note::Type::SLEEP) continue;
		float alpha = it->power;
		Texture* t1;
		Texture* t2;
		switch (it->type) {
			case Note::Type::NORMAL:
			case Note::Type::SLIDE:
				t1 = &m_notebar; t2 = &m_notebar_hl;
			break;
			case Note::Type::GOLDEN:
			case Note::Type::GOLDENRAP: //fallthrough
				t1 = &m_notebargold; t2 = &m_notebargold_hl;
			break;
			case Note::Type::FREESTYLE:  // Freestyle notes use custom handling
			case Note::Type::RAP: //handle RAP notes like freestyle for now
			{
				Dimensions dim;
				dim.middle(static_cast<float>(m_view.base_x + 0.5f * (it->begin + it->end) * pixUnit)).center(static_cast<float>(m_view.base_y + it->note * m_view.unit)).stretch(static_cast<float>(it->end - it->begin) * pixUnit, -m_view.unit * 12.0f);
				float xoffset = static_cast<float>(0.1 * m_time / m_notebarfs.dimensions.ar());
				m_notebarfs.draw(window, dim, TexCoords(xoffset, 0.0f, xoffset + dim.ar() / m_notebarfs.dimensions.ar(), 1.0f));
				if (alpha > 0.0f) {
					float xoffset = static_cast<float>(rand() / double(RAND_MAX));
					m_notebarfs_hl.draw(window, dim, TexCoords(xoffset, 0.0f, xoffset + dim.ar() / m_notebarfs_hl.dimensions.ar(), 1.0f));
				}
			}
			continue;
			case Note::Type::SLEEP:
			case Note::Type::TAP:
			case Note::Type::HOLDBEGIN:
			case Note::Type::HOLDEND:
			case Note::Type::ROLL:
			case Note::Type::MINE:
			case Note::Type::LIFT:
			default:
				throw std::logic_error("Unknown note type: don't know how to render");
		}
		auto const& note = m_scaler->notes[static_cast<size_t>(it - m_vocal.notes.begin())];
		auto bar = m_view.bar(note, barHeight());
		drawNotebar(window, *t1, bar);
		if (alpha > 0.0f) {
			ColorTrans c(window, Color::alpha(alpha));
			drawNotebar(window, *t2, bar);
		}
	}
}

float NoteGraph::barHeight() {
	return static_cast<float>(2.0 * thresholdForFullScore());
}

float NoteGraph::waveThickness(){
	return static_cast<float>(thresholdForNonzeroScore() - thresholdForFullScore());
}

namespace {
	void strip(glutil::VertexArray& va) {
		if (va.size() > 3) va.draw();
		va.clear();
	}
}

void NoteGraph::drawWaves(Window& window, Database const& database) {
	if (m_vocal.notes.empty()) return; // Cannot draw without notes
	UseTexture tblock(window, m_wave);
	auto sortedPlayers = std::list<std::reference_wrapper<const Player>>(database.cur.begin(), database.cur.end());
	sortedPlayers.sort([](const Player& playerOne, const Player& playerTwo) {return playerOne.m_score < playerTwo.m_score; });
	for (const Player& player: sortedPlayers) {
		if (player.m_vocal.name != m_vocal.name)
			continue;
		auto const& notes = m_scaler->notes;
		auto const& pitch = player.m_pitch;
		m_view.wave({notes.data(), notes.size()}, {pitch.data(), pitch.size()}, m_vocal.scale.tuning(), waveThickness(), m_waveVertices);
		glutil::VertexArray va;
		glmath::vec4 color(player.m_color.r, player.m_color.g, player.m_color.b, 1.0f);
		for (auto const& p: m_waveVertices) {
			if (p.v == 0.5f) strip(va);
			va.texCoord(p.u, p.v).color(color).vertex(p.x, p.y);
		}
		strip(va);
	}
}
