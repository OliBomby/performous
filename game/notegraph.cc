#include "notegraph.hh"

#include "configuration.hh"
#include "database.hh"
#include "player.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

NoteGraph::NoteGraph(VocalTrack& vocal):
  m_vocal(vocal),
  m_notelines(findFile("notelines.svg")), m_wave(findFile("wave.svg")),
  m_star(findFile("star.svg")), m_star_hl(findFile("star_glow.svg")),
  m_notebar(findFile("notebar.svg")), m_notebar_hl(findFile("notebar_hi.svg")),
  m_notebarfs(findFile("notebarfs.svg")), m_notebarfs_hl(findFile("notebarfs_hi.svg")),
  m_notebargold(findFile("notebargold.svg")), m_notebargold_hl(findFile("notebargold_hi.svg")),
  m_graph(notegraph::graph(vocal, config["game/notegraphscalingmode"].ui())) {}

namespace {
	void drawNotebar(Window& window, Texture const& texture, notegraph::Bar const& bar) {
		glutil::VertexArray va;
		UseTexture tblock(window, texture);
		for (auto const& p: bar.vertices) va.texCoord(p.u, p.v).vertex(p.x, p.y);
		va.draw();
	}
}

void NoteGraph::draw(Window& window, double time, Database const& database, notegraph::SingerPosition position) {
	m_graph->prepare(m_vocal, time, position, config["game/difficulty"].ui(), m_notebarfs.dimensions.ar());
	auto const& frame = m_graph->frame();
	if (frame.alpha == 0.0f) return;
	ColorTrans c(window, Color::alpha(frame.alpha));
	drawNotes(window, frame);
	if (config["game/pitch"].b()) drawWaves(window, database, frame);

	for (auto const& award: frame.stars) {
		auto const& star = award.star;
		auto const& color = award.color;
		float zoom = star.zoom;
		using namespace glmath;
		Transform trans(window, translate(vec3(star.x, star.y, 0.0f)) * rotate(star.rotation, vec3(0.0f, 0.0f, 1.0f)));
		{
			ColorTrans glow(window, Color(color.r, color.g, color.b, color.a));
			m_star_hl.draw(window, Dimensions().stretch(zoom*1.2f, zoom*1.2f).center().middle(), TexCoords());
		}
		m_star.draw(window, Dimensions().stretch(zoom, zoom).center().middle(), TexCoords());
	}
}

void NoteGraph::drawNotes(Window& window, notegraph::StaffFrame const& frame) {
	m_notelines.draw(window, Dimensions().stretch(frame.width, frame.height).middle(frame.x).center(frame.y),
		TexCoords(0.0f, frame.texture_top, 1.0f, frame.texture_bottom));

	for (auto const& item: frame.bars) {
		if (item.style == notegraph::Style::Freestyle) {
			auto const& strip = item.strip;
			Dimensions dim;
			dim.middle(strip.x).center(strip.y).stretch(strip.width, strip.height);
			m_notebarfs.draw(window, dim, TexCoords(strip.offset, 0.0f, strip.offset + dim.ar() / m_notebarfs.dimensions.ar(), 1.0f));
			if (item.power > 0.0f) {
				float offset = static_cast<float>(rand() / double(RAND_MAX));
				m_notebarfs_hl.draw(window, dim, TexCoords(offset, 0.0f, offset + dim.ar() / m_notebarfs_hl.dimensions.ar(), 1.0f));
			}
			continue;
		}
		bool gold = item.style == notegraph::Style::Golden;
		drawNotebar(window, gold ? m_notebargold : m_notebar, item.bar);
		if (item.power > 0.0f) {
			ColorTrans c(window, Color::alpha(item.power));
			drawNotebar(window, gold ? m_notebargold_hl : m_notebar_hl, item.bar);
		}
	}
}

namespace {
	void strip(glutil::VertexArray& va) {
		if (va.size() > 3) va.draw();
		va.clear();
	}
}

void NoteGraph::drawWaves(Window& window, Database const& database, notegraph::StaffFrame const& frame) {
	if (m_vocal.line.notes.empty()) return; // Cannot draw without notes
	UseTexture tblock(window, m_wave);
	auto sortedPlayers = std::list<std::reference_wrapper<const Player>>(database.cur.begin(), database.cur.end());
	sortedPlayers.sort([](const Player& playerOne, const Player& playerTwo) {return playerOne.m_score < playerTwo.m_score; });
	for (const Player& player: sortedPlayers) {
		if (player.m_vocal.name != m_vocal.name)
			continue;
		auto const& pitch = player.m_pitch;
		frame.view.wave(chart(), {pitch.data(), pitch.size()}, m_vocal.tuning, frame.wave_width, m_waveVertices);
		glutil::VertexArray va;
		glmath::vec4 color(player.m_color.r, player.m_color.g, player.m_color.b, 1.0f);
		for (auto const& p: m_waveVertices) {
			if (p.v == 0.5f) strip(va);
			va.texCoord(p.u, p.v).color(color).vertex(p.x, p.y);
		}
		strip(va);
	}
}
