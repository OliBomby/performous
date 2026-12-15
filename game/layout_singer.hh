#pragma once

#include "instruments.hh"
#include "opengl_text.hh"
#include "notegraph.hh"
#include "configuration.hh"
#include "graphic/color_trans.hh"

class Database;

class LayoutSinger final: public sing::SingerView {
  public:
	using PositionMode = notegraph::SingerPosition;
	/// notegraph::SingTheme is optional if you want to use drawScore only
	LayoutSinger(VocalTrack& vocal, Database& database, std::shared_ptr<notegraph::SingTheme> theme = std::make_shared<notegraph::SingTheme>(notegraph::sing_theme(TextRenderer{})));
	charts::VocalLine const& part() const override { return m_vocal.line; }
	void staff(Window&, double time, PositionMode position) override;
	void lyric(Window&, notegraph::Line const&) override;
	void drawScore(Window&, PositionMode position) override;

  private:
	VocalTrack& m_vocal;
	NoteGraph m_noteGraph;
	std::unique_ptr<Texture> m_player_icon;
	std::unique_ptr<SvgTxtThemeSimple> m_score_text[4];
	std::unique_ptr<SvgTxtThemeSimple> m_line_rank_text[4];
	Database& m_database;
	std::shared_ptr<notegraph::SingTheme> m_theme;
};
