#pragma once

#include "configuration.hh"
#include "fs.hh"
#include "opengl_text.hh"
#include "texture.hh"
#include "performous-core/src/game.rs.h"

/// class for printing dialogues
class Dialog {
  public:
	/// constructor
	Dialog(std::string const& text);
	/// draws dialogue
	void draw(Window&);

  private:
	std::string m_text;
	Texture m_dialog;
	SvgTxtTheme m_svgText;
	rust::Box<desktop::Notification> m_motion = desktop::notification();
};
