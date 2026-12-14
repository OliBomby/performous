#include "notegraph.hh"

#include "configuration.hh"
#include "database.hh"
#include "player.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

NoteGraph::NoteGraph(VocalTrack const& vocal, NoteGraphScalerPtr const& scaler):
  m_vocal(vocal),
  m_notelines(findFile("notelines.svg")), m_wave(findFile("wave.svg")),
  m_star(findFile("star.svg")), m_star_hl(findFile("star_glow.svg")),
  m_notebar(findFile("notebar.svg")), m_notebar_hl(findFile("notebar_hi.svg")),
  m_notebarfs(findFile("notebarfs.svg")), m_notebarfs_hl(findFile("notebarfs_hi.svg")),
  m_notebargold(findFile("notebargold.svg")), m_notebargold_hl(findFile("notebargold_hi.svg")),
  m_nlTop(0.0, 4.0), m_nlBottom(0.0, 4.0), m_scaler(scaler)
{
	m_nlTop.setTarget(m_vocal.noteMax, true);
	m_nlBottom.setTarget(m_vocal.noteMin, true);
	m_vocal.highlights.reset_stars(m_vocal.line.notes.size());

	m_scaler->initialize(vocal);
}

namespace {
	void drawNotebar(Window& window, Texture const& texture, notegraph::Bar const& bar) {
		glutil::VertexArray va;
		UseTexture tblock(window, texture);
		for (auto const& p: bar.vertices) va.texCoord(p.u, p.v).vertex(p.x, p.y);
		va.draw();
	}
}

void NoteGraph::draw(Window& window, double time, Database const& database, notegraph::SingerPosition position) {
	m_staff.scroll(chart(), time);
	auto range = m_scaler->calculate(m_vocal, m_staff.first, time);
	if (range.min2 <= range.max2) {
		m_nlTop.setRange(range.max2, range.max1);
		m_nlBottom.setRange(range.min1, range.min2);
	}
	auto layout = notegraph::placement(position);
	auto top = m_nlTop.get();
	auto bottom = m_nlBottom.get();
	m_view = notegraph::project(time, top, bottom, layout.height, layout.x, layout.y);
	if (m_staff.alpha == 0.0f) return;
	ColorTrans c(window, Color::alpha(m_staff.alpha));
	drawNotes(window, layout);
	if (config["game/pitch"].b())
		drawWaves(window, database);

	// Draw a star for well sung notes
	for (auto index = m_staff.first; index < m_staff.end; ++index) {
		float player_star_offset = 0;
		for (auto const& color: m_vocal.highlights.notes.at(index).stars) {
			auto const& note = m_scaler->notes[index];
			auto star = m_view.star(note, player_star_offset, layout.small_stars);
			float zoom = star.zoom;
			using namespace glmath;
			Transform trans(window, translate(vec3(star.x, star.y, 0.0f)) * rotate(star.rotation, vec3(0.0f, 0.0f, 1.0f)));
			{
				ColorTrans c(window, Color(color.r, color.g, color.b, color.a));
				m_star_hl.draw(window, Dimensions().stretch(zoom*1.2f, zoom*1.2f).center().middle(), TexCoords());
			}
			m_star.draw(window, Dimensions().stretch(zoom, zoom).center().middle(), TexCoords());
			player_star_offset += 0.8f;
		}
	}
}

void NoteGraph::drawNotes(Window& window, notegraph::Placement const& layout) {
	// Draw note lines
	m_notelines.draw(window, Dimensions().stretch(layout.width, (m_view.max - m_view.min - 13) * m_view.unit).middle(layout.x).center(layout.y), TexCoords(0.0f, (-m_view.min - 7.0f) / 12.0f, 1.0f, (-m_view.max + 6.0f) / 12.0f));

	// Draw notes
	for (auto index = m_staff.first; index < m_staff.end; ++index) {
		auto type = static_cast<Note::Type>(m_vocal.line.notes[index].kind);
		if (type == Note::Type::SLEEP) continue;
		float alpha = m_vocal.highlights.notes.at(index).power;
		Texture* t1;
		Texture* t2;
		switch (type) {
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
				auto strip = m_view.freestyle(m_scaler->notes[index], m_notebarfs.dimensions.ar());
				Dimensions dim;
				dim.middle(strip.x).center(strip.y).stretch(strip.width, strip.height);
				float xoffset = strip.offset;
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
		auto const& note = m_scaler->notes[index];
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
	if (m_vocal.line.notes.empty()) return; // Cannot draw without notes
	UseTexture tblock(window, m_wave);
	auto sortedPlayers = std::list<std::reference_wrapper<const Player>>(database.cur.begin(), database.cur.end());
	sortedPlayers.sort([](const Player& playerOne, const Player& playerTwo) {return playerOne.m_score < playerTwo.m_score; });
	for (const Player& player: sortedPlayers) {
		if (player.m_vocal.name != m_vocal.name)
			continue;
		auto const& notes = m_scaler->notes;
		auto const& pitch = player.m_pitch;
		m_view.wave({notes.data(), notes.size()}, {pitch.data(), pitch.size()}, m_vocal.tuning, waveThickness(), m_waveVertices);
		glutil::VertexArray va;
		glmath::vec4 color(player.m_color.r, player.m_color.g, player.m_color.b, 1.0f);
		for (auto const& p: m_waveVertices) {
			if (p.v == 0.5f) strip(va);
			va.texCoord(p.u, p.v).color(color).vertex(p.x, p.y);
		}
		strip(va);
	}
}
