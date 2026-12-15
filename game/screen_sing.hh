#pragma once

#include <memory>

#include "audio.hh"
#include "configuration.hh"
#include "menu.hh"
#include "opengl_text.hh"
#include "performous-core/src/scores.rs.h"
#include "screen.hh"
#include "texture.hh"

#include "performous-core/src/sing.rs.h"

namespace devices { struct Session; }
namespace assets { struct Backgrounds; }
namespace highscores { struct Store; }
#include "song_fwd.hh"

/// class for actual singing screen
class ScreenSing: public Screen {
  public:
	/// constructor
	ScreenSing(Game& game, devices::Session& audio, highscores::Store& database, assets::Backgrounds& bgs);
	void enter();
	void exit();
	void reloadGL();
	void screenInput(desktop::ScreenInput const& event) override;
	void manageEvent(input::Action const& event);
	void prepare();
	void draw();

  private:
	struct Host;

	devices::Session& m_audio;
	highscores::Store& m_database;
	assets::Backgrounds& m_backgrounds;
	std::shared_ptr<Song> const& song() const noexcept;
	rust::Box<sing::Stage> m_stage = sing::stage();
};

