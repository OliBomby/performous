#include "scorewindow.hh"

#include "database.hh"
#include "unicode.hh"

#include <algorithm>

namespace {
	using highscores::Award;
	using highscores::Category;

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

ScoreWindow::ScoreWindow(Game& game, Instruments& instruments, Database& database):
  m_game(game),
  m_database(database),
  m_bg(findFile("score_window.svg")),
  m_scoreBar(findFile("score_bar_bg.svg"), findFile("score_bar_fg.svg"), ProgressBar::Mode::VERTICAL, 0.0f, 0.0f, false),
  m_score_text(findFile("score_txt.svg")),
  m_score_rank(findFile("score_rank.svg"))
{
	game.showLogo();
	auto& board = *m_database.scores;
	board.collect(*m_database.cur);
	instruments.erase(std::remove_if(instruments.begin(), instruments.end(), [](auto const& i) {
		return !highscores::active(i->getScore(), Category::Band);
	}), instruments.end());
	for (auto const& i: instruments) {
		board.instrument(i->getScore(), i->getGraphType(), UnicodeUtil::toTitle(i->getModeId()), i->getTrack());
	}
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
		m_scoreBar.dimensions.fixed_width(0.09f).middle(bar.x).bottom_at(0.20f);
		m_scoreBar.draw(window, bar.fraction);
		m_score_text.render(std::string(row.text));
		m_score_text.dimensions().middle(bar.x).top_at(0.24f).fixed_height(0.042f);
		m_score_text.draw(window);
		m_score_text.render(std::string(row.label));
		m_score_text.dimensions().middle(bar.x).top_at(0.20f).fixed_height(0.042f);
		m_score_text.draw(window);
	}
	m_score_rank.draw(window, m_rank);
}

bool ScoreWindow::empty() {
	return m_database.scores->rows().empty();
}

