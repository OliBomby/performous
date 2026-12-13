#pragma once

#include "theme.hh"
#include "opengl_text.hh"
#include "notegraph.hh"
#include "configuration.hh"
#include "graphic/color_trans.hh"

#include <vector>

class Database;

class LayoutSinger {
  public:
	using PositionMode = notegraph::SingerPosition;
	/// ThemeSing is optional if you want to use drawScore only
	LayoutSinger(VocalTrack& vocal, Database& database, NoteGraphScalerPtr const&, std::shared_ptr<ThemeSing> theme = std::make_shared<ThemeSing>());
	~LayoutSinger();
	void reset();
	void draw(Window&, double time, PositionMode position = LayoutSinger::PositionMode::FULL);
	void drawScore(Window&, PositionMode position);
	double lyrics_begin() const;
	void hideLyrics(bool hide = true) { m_hideLyrics = hide; }

  private:
	VocalTrack& m_vocal;
	NoteGraph m_noteGraph;
	rust::Box<notegraph::Lyrics> m_lyrics;
	std::vector<TZoomText> m_sentence;
	std::unique_ptr<Texture> m_player_icon;
	std::unique_ptr<SvgTxtThemeSimple> m_score_text[4];
	std::unique_ptr<SvgTxtThemeSimple> m_line_rank_text[4];
	Database& m_database;
	std::shared_ptr<ThemeSing> m_theme;
	bool m_hideLyrics;
};
