#pragma once

class Database;

#include "performous-core/src/sing.rs.h"
#include "progressbar.hh"
#include "texture.hh"
#include "opengl_text.hh"

/// shows score at end of song
class ScoreWindow {
  public:
	ScoreWindow(Game&, sing::Band& instruments, Database& database);

	/// draws ScoreWindow
	void draw();
	bool empty();

  private:
	Game& m_game;
	Database& m_database;
	Texture m_bg;
	ProgressBar m_scoreBar;
	rust::Box<notegraph::Text> m_score_text;
	notegraph::Label m_score_rank;
	std::string m_rank;
};

