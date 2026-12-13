#include "layout_singer.hh"

#include "configuration.hh"
#include "fs.hh"
#include "song.hh"
#include "database.hh"
#include "graphic/color_trans.hh"

#include <list>
#include <fmt/format.h>

LayoutSinger::LayoutSinger(VocalTrack& vocal, Database& database, NoteGraphScalerPtr const& scaler, std::shared_ptr<ThemeSing> theme):
  m_vocal(vocal), m_noteGraph(vocal, scaler), m_lyrics(notegraph::lyrics()), m_database(database), m_theme(theme), m_hideLyrics() {
	m_score_text[0] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_score_text[1] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_score_text[2] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_score_text[3] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_line_rank_text[0] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_line_rank_text[1] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_line_rank_text[2] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
	m_line_rank_text[3] = std::make_unique<SvgTxtThemeSimple>(findFile("sing_score_text.svg"), config["graphic/text_lod"].f());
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
	size_t index = 0, active = 0;
	for (auto const& player: m_database.cur) {
		auto slot = index++ % 4;
		if (player.m_vocal.name != m_vocal.name) continue;
		Color color(player.m_color.r, player.m_color.g, player.m_color.b, player.activity());
		if (color.a == 0.0f) continue;
		auto& score = *m_score_text[slot];
		score.render(fmt::format("{:04d}", player.getScore()));
		auto layout = notegraph::score_layout(position, m_database.cur.size(), active++,
			player.m_prevLineScore, player.m_feedbackFader.get());
		auto place = [&](Dimensions& dim, float x, float y, float size, bool icon = false) {
			if (layout.align_right) dim.right(x);
			else if (icon) dim.left(x);
			else dim.middle(x);
			if (icon && !layout.align_right) dim.fixedWidth(size);
			else dim.fixedHeight(size);
			if (layout.center_y) dim.center(y);
			else dim.screenTop(y);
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
	// Draw notes and pitch waves (only when not in karaoke mode)
	if (!config["game/karaoke_mode"].ui()) {
		switch(position) {
			case LayoutSinger::PositionMode::FULL:
				m_noteGraph.draw(window, time, m_database, NoteGraph::Position::FULLSCREEN);
				break;
			case LayoutSinger::PositionMode::TOP:
				m_noteGraph.draw(window, time, m_database, NoteGraph::Position::TOP);
				break;
			case LayoutSinger::PositionMode::BOTTOM:
				m_noteGraph.draw(window, time, m_database, NoteGraph::Position::BOTTOM);
				break;
			case LayoutSinger::PositionMode::LEFT:
			case LayoutSinger::PositionMode::RIGHT:
				m_noteGraph.draw(window, time, m_database, NoteGraph::Position::LEFT);
				break;
		}
	}

	if (!m_hideLyrics) {
		auto chart = m_noteGraph.chart();
		m_lyrics->advance(chart, time);
		if (m_theme) {
			auto layout = notegraph::layout(position, config["game/karaoke_mode"].ui());
			Dimensions pos;
			if (layout.bottom) pos.screenBottom(layout.y);
			else pos.center(layout.y);
			m_lyrics->lines(chart, time, layout.spacing, config["game/Textstyle"].ui() != 0);
			bool current = true;
			for (auto const& line: m_lyrics->visible()) {
				pos.move(0.0f, line.offset);
				m_sentence.clear();
				m_sentence.reserve(line.zoom.size());
				auto index = line.start;
				for (float zoom: line.zoom) {
					m_sentence.emplace_back(m_vocal.notes.at(index++).syllable);
					m_sentence.back().factor = zoom;
				}
				auto& text = current ? m_theme->lyrics_now : m_theme->lyrics_next;
				ColorTrans c(window, Color::alpha(line.alpha));
				text.dimensions = pos;
				text.draw(window, m_sentence, true);
				current = false;
				pos.move(0.0f, layout.spacing);
			}
		}
	}

	if (!config["game/karaoke_mode"].ui()) drawScore(window, position);
}

double LayoutSinger::lyrics_begin() const {
	return m_lyrics->next_begin(m_noteGraph.chart());
}
