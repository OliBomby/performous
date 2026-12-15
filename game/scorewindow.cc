#include "scorewindow.hh"
#include "game.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

#include "database.hh"

namespace {
	using highscores::Award;

	std::string awardText(Award award) {
		switch (award) {
			case Award::NoPlayer: return _("No player!");
			case Award::HitSinger: return _("Hit singer");
			case Award::LeadSinger: return _("Lead singer");
			case Award::Maniac: return _("Maniac");
			case Award::Hoofer: return _("Hoofer");
			case Award::Virtuoso: return _("Virtuoso");
			case Award::Rocker: return _("Rocker");
			case Award::RisingStar: return _("Rising star");
			case Award::Amateur: return _("Amateur");
			case Award::Loser: return _("Loser");
			case Award::ToneDeaf: return _("Tone deaf");
		}
		return {};
	}
}

ScoreWindow::ScoreWindow(Game& game, sing::Band& instruments, Database& database):
  m_game(game),
  m_database(database),
  m_bg(findFile("score_window.svg")),
  m_scoreBar(findFile("score_bar_bg.svg"), findFile("score_bar_fg.svg"), ProgressBar::Mode::VERTICAL, 0.0f, 0.0f, false),
  m_score_text(notegraph::result_text(TextRenderer{})),
  m_score_rank(notegraph::load_label(TextRenderer{}, "score_rank.svg", 1.f))
{
	game.showLogo();
	auto& board = *m_database.scores;
	board.collect(*m_database.cur);
	board.collect_band(instruments);
	m_rank = awardText(board.rank());
	m_bg.dimensions.centered(0.0f, 0.0f);
}

/**
  * \brief   Draw the individual high scores at the end of the song.  
  * \note    This is part of the end-of-song screen showing player hiscores.
  *          It is _not_ the hiscore table that lists historical hiscores.
  */
void ScoreWindow::draw() {
	auto& window = m_game.getWindow();
	Transform trans(window, display::translation(0.0f, m_database.scores->offset(), 0.0f));
	m_bg.draw(window);
	for (auto const& row: m_database.scores->rows()) {
		auto const& color = row.color;
		ColorTrans c(window, Color(color.r, color.g, color.b));
		auto const& bar = row.bar;
		bar.place_bar(m_scoreBar.dimensions);
		m_scoreBar.draw(window, bar.fraction);
		m_score_text->prepare_string(TextRenderer{}, std::string(row.text));
		bar.place_score(m_score_text->area());
		m_score_text->draw_simple(window);
		m_score_text->prepare_string(TextRenderer{}, std::string(row.label));
		bar.place_label(m_score_text->area());
		m_score_text->draw_simple(window);
	}
	m_score_rank.draw(TextRenderer{}, window, m_rank);
}

bool ScoreWindow::empty() {
	return m_database.scores->rows().empty();
}

