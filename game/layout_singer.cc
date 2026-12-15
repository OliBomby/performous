#include "layout_singer.hh"

#include "configuration.hh"
#include "fs.hh"
#include "song.hh"
#include "database.hh"
#include "graphic/color_trans.hh"

LayoutSinger::LayoutSinger(VocalTrack& vocal, Database& database, std::shared_ptr<ThemeSing> theme):
  m_vocal(vocal), m_noteGraph(vocal), m_lyrics(notegraph::lyrics()), m_database(database), m_theme(theme), m_hideLyrics() {
	for (auto& score: m_score_text)
		score = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	for (auto& rank: m_line_rank_text)
		rank = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_player_icon = std::make_unique<Texture>(findFile("sing_pbox.svg"));
}

LayoutSinger::~LayoutSinger() {}

void LayoutSinger::reset() {
	m_lyrics->reset();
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
		auto& score = *m_score_text[slot];
		score.render(std::string(row.text));
		auto const& layout = row.layout;
		auto place = [&](textures::Layout& dim, float x, float y, float size, bool icon = false) {
			if (layout.align_right) dim.right_at(x);
			else if (icon) dim.left_at(x);
			else dim.middle(x);
			if (icon && !layout.align_right) dim.fixed_width(size);
			else dim.fixed_height(size);
			if (layout.center_y) dim.center(y);
			else dim.screen_top(y);
		};
		place(m_player_icon->dimensions, layout.icon_x, layout.icon_y, layout.icon_size, true);
		place(score.dimensions(), layout.score_x, layout.y, layout.score_size);
		{
			ColorTrans c(window, color);
			m_player_icon->draw(window);
			score.draw(window);
		}
		if (layout.rank != notegraph::Rank::Hidden) {
			auto& rank = *m_line_rank_text[slot];
			rank.render(rankText(layout.rank));
			place(rank.dimensions(), layout.rank_x, layout.rank_y, layout.rank_size);
			color.a = layout.rank_alpha;
			ColorTrans c(window, color);
			rank.draw(window);
		}
	}
}

void LayoutSinger::draw(Window& window, double time, PositionMode position) {
	auto karaoke = config["game/karaoke_mode"].ui();
	if (!karaoke) m_noteGraph.draw(window, time, m_database, position);

	if (!m_hideLyrics) {
		auto chart = m_noteGraph.chart();
		if (m_theme) {
			m_lyrics->prepare_lines(chart, time, position, karaoke, config["game/Textstyle"].ui() != 0);
			for (auto const& line: m_lyrics->visible()) {
				auto& text = line.current ? m_theme->lyrics_now : m_theme->lyrics_next;
				ColorTrans c(window, Color::alpha(line.alpha));
				textures::Layout pos{};
				if (line.bottom) pos.screen_bottom(line.y);
				else pos.center(line.y);
				text.dimensions = pos;
				text.draw(window, m_vocal.line, line);
			}
		} else {
			m_lyrics->advance(chart, time);
		}
	}

	if (!karaoke) drawScore(window, position);
}

double LayoutSinger::lyrics_begin() const {
	return m_lyrics->next_begin(m_noteGraph.chart());
}
