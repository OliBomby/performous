#include "layout_singer.hh"

#include "configuration.hh"
#include "fs.hh"
#include "song.hh"
#include "database.hh"
#include "graphic/color_trans.hh"

LayoutSinger::LayoutSinger(VocalTrack& vocal, Database& database, std::shared_ptr<notegraph::SingTheme> theme):
  m_vocal(vocal), m_noteGraph(vocal), m_labels(notegraph::singer_labels(TextRenderer{})), m_database(database), m_theme(std::move(theme)) {
	m_player_icon = std::make_unique<Texture>(findFile("sing_pbox.svg"));
}

namespace {
	std::string rankText(notegraph::Rank rank) {
		using Rank = notegraph::Rank;
		switch (rank) {
			case Rank::Perfect: return _("Perfect");
			case Rank::Excellent: return _("Excellent");
			case Rank::Great: return _("Great");
			case Rank::Good: return _("Good");
			case Rank::Ok: return _("OK");
			case Rank::Hidden: return {};
		}
		return {};
	}
}

void LayoutSinger::drawScore(Window& window, PositionMode position) {
	m_database.cur->prepare_scores(m_vocal.name, position);
	for (auto const& row: m_database.cur->score_rows()) {
		auto slot = row.slot;
		Color color(row.color.r, row.color.g, row.color.b, row.color.a);
		auto& score = *m_labels.scores.at(slot);
		score.prepare_string(TextRenderer{}, std::string(row.text));
		auto const& layout = row.layout;
		layout.place_score(m_player_icon->dimensions, score.area());
		{
			ColorTrans c(window, color);
			m_player_icon->draw(window);
			score.draw_simple(window);
		}
		if (layout.rank != notegraph::Rank::Hidden) {
			auto& rank = *m_labels.ranks.at(slot);
			rank.prepare_string(TextRenderer{}, rankText(layout.rank));
			layout.place_rank(rank.area());
			color.a = layout.rank_alpha;
			ColorTrans c(window, color);
			rank.draw_simple(window);
		}
	}
}

void LayoutSinger::staff(Window& window, double time, PositionMode position) {
	m_noteGraph.draw(window, time, m_database, position);
}

void LayoutSinger::lyric(Window& window, notegraph::Line const& line) {
	if (!m_theme) return;
	auto& text = line.current ? m_theme->lyrics_now : m_theme->lyrics_next;
	ColorTrans c(window, Color::alpha(line.alpha));
	text.dimensions = line.position();
	text.draw_lyrics(TextRenderer{}, window, m_vocal.line, line);
}
