#pragma once

#include <string>

namespace desktop { struct ScreenInput; }
namespace input { struct Action; }
class Game;

/// Abstract Class for screens
class Screen {
  public:
	/// constructor
	Screen(Game &game, std::string const& name): m_game(game), m_name(name) {}
	virtual ~Screen() {}
	/// Event handler for navigation events
	virtual void manageEvent(input::Action const& event) = 0;
	/// All platform activity that passes the global shortcuts.
	virtual void screenInput(desktop::ScreenInput const&) {}
	/// prepare screen for drawing
	virtual void prepare() {}
	/// draws screen
	virtual void draw() = 0;
	/// enters screen
	virtual void enter() = 0;
	/// exits screen
	virtual void exit() = 0;
	/// reloads OpenGL textures but avoids restarting music etc.
	virtual void reloadGL() { exit(); enter(); }
	/// returns screen name
	std::string getName() const { return m_name; }
	/// returns game
	Game& getGame() const { return m_game; }

  private:
	Game &m_game;
	std::string m_name;
};
