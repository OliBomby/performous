#include "scorewindow.hh"

#include "database.hh"
#include "unicode.hh"

#include <algorithm>
#include <vector>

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
  m_pos(0.8f, 2.0f),
  m_bg(findFile("score_window.svg")),
  m_scoreBar(findFile("score_bar_bg.svg"), findFile("score_bar_fg.svg"), ProgressBar::Mode::VERTICAL, 0.0f, 0.0f, false),
  m_score_text(findFile("score_txt.svg")),
  m_score_rank(findFile("score_rank.svg"))
{
	game.showLogo();
	m_pos.setTarget(0.0);
	m_database.scores.clear();
	std::vector<ScoreItem> candidates;
	std::vector<highscores::ResultItem> scores;
	candidates.reserve(m_database.cur.size() + instruments.size());
	scores.reserve(m_database.cur.size() + instruments.size());
	auto add = [&](unsigned score, input::DevType type, std::string const& track, std::string const& name, Color color) {
		auto category = type == input::DevType::VOCALS ? Category::Singing :
			(type == input::DevType::DANCEPAD ? Category::Dancing : Category::Band);
		candidates.emplace_back(score, type, track, name, color);
		scores.push_back({score, category});
	};

	// Singers
	m_database.cur.remove_if([](Player const& p){ return !highscores::active(p.getScore(), Category::Singing); }); // Dead.
	for (Player const& p: m_database.cur) {
		add(p.getScore(), input::DevType::VOCALS, "Vocals", "vocals", Color(p.m_color.r, p.m_color.g, p.m_color.b));
	}

	// Instruments
	instruments.erase(std::remove_if(instruments.begin(), instruments.end(),[](std::unique_ptr<InstrumentGraph> const& i){ return !highscores::active(i->getScore(), Category::Band); }), instruments.end()); // Dead.
	for (std::unique_ptr<InstrumentGraph> const& i: instruments) {
		input::DevType const& type = i->getGraphType();
		std::string const& track_simple = i->getTrack();
		std::string const& track = UnicodeUtil::toTitle(i->getModeId()); // Capitalize
		Color color = Color(1.0f, 0.0f, 0.0f);

		if (track_simple == TrackName::DRUMS)
			color = Color(0.1f, 0.1f, 0.1f);
		else if (track_simple == TrackName::BASS)
			color = Color(0.5f, 0.3f, 0.1f);

		add(i->getScore(), type, track, track_simple, color);
	}

	auto results = highscores::results({scores.data(), scores.size()});
	for (auto i: results.order) m_database.scores.push_back(std::move(candidates.at(i)));
	m_rank = awardText(results.award);
	m_bg.dimensions.middle().center();
}

/**
  * \brief   Draw the individual high scores at the end of the song.  
  * \note    This is part of the end-of-song screen showing player hiscores.
  *          It is _not_ the hiscore table that lists historical hiscores.
  */
void ScoreWindow::draw() {
	using namespace glmath;
	auto& window = m_game.getWindow();
	Transform trans(window, translate(vec3(0.0f, static_cast<float>(m_pos.get()), 0.0f)));
	m_bg.draw(window);
	unsigned i = 0;
	for (ScoreItem const& s: m_database.scores) {
		unsigned score = s.score;
		ColorTrans c(window, s.color);
		auto bar = highscores::bar(score, i, m_database.scores.size());
		m_scoreBar.dimensions.fixedWidth(0.09f).middle(bar.x).bottom(0.20f);
		m_scoreBar.draw(window, bar.fraction);
		m_score_text.render(std::to_string(score));
		m_score_text.dimensions().middle(bar.x).top(0.24f).fixedHeight(0.042f);
		m_score_text.draw(window);
		m_score_text.render(s.track_simple);
		m_score_text.dimensions().middle(bar.x).top(0.20f).fixedHeight(0.042f);
		m_score_text.draw(window);
		++i;
	}
	m_score_rank.draw(window, m_rank);
}

bool ScoreWindow::empty() {
	return m_database.scores.empty();
}

