#pragma once

#include <memory>
#include <string>
#include "controllers.hh"
#include "performous-core/src/game.rs.h"

#include "opengl_text.hh"
#include "graphic/window.hh"
#include "performous-core/src/playlist.rs.h"
#include "fbo.hh"
#include "audio.hh"
#include "screen.hh"
#include "i18n.hh"

class Game {
  public:
	Game(Window& window);
	~Game();
	desktop::Desktop& runtime() { return *m_state; }
	/// Switches active screen
	void activateScreen(std::string const& name);
	/// Prepare (slow loading operations) of the current screen for rendering
	void prepareScreen();
	/// Draws the current screen and possible transition effects
	void drawScreen(desktop::Layer layer);
	/// Reload OpenGL resources (after fullscreen toggle etc)
	void reloadGL() { if (auto screen = getCurrentScreen()) screen->reloadGL(); }
	/// Returns pointer to current Screen
	Screen* getCurrentScreen();
	/// Returns pointer to Screen for given name
	Screen* getScreen(std::string const& name);
	/// Returns a reference to the window
	Window& window() { return m_window; }

	/// Draw a loading progress indication
	void loading(std::string const& message, float progress);
	/// Draw an error notification and quit
	void fatalError(std::string const& message);
	/// Set a message to flash in current screen
	void flashMessage(std::string const& message, float fadeIn=0.5f, float hold=1.5f, float fadeOut=1.0f);
	void flashSetting(rust::Str key);
	/// Create a new dialog message
	void dialog(std::string const& text);
	/// Close dialog and return true if it was opened in the first place
	bool closeDialog();
	/// Returns true if dialog is open
	bool isDialogOpen() { return m_banners->dialog_open(); }

	/// Sets finished to true
	void finished();
	/// Returns finished state
	bool isFinished() const;
	/// Show performous logo
	desktop::Banners& banners() noexcept { return *m_banners; }
	void showLogo(bool show = true) { m_banners->show_logo(show); }
	///global playlist access
	playlist::NowPlaying& playing() noexcept { return *m_playing; }
	playlist::Queue const& getCurrentPlayList() const { return *currentPlaylist; }
#ifdef USE_WEBSERVER
	void notificationFromWebserver(std::string message) { m_webserverMessage = message; }
	std::string subscribeWebserverMessages() { return m_webserverMessage; }
#endif

	Window& getWindow() { return m_window; }
	devices::Session& getAudio() { return *m_audio; }

private:
	Window& m_window;
	rust::Box<devices::Session> m_audio = openAudio();

public:
	rust::Box<input::ControllerState> controllers = input::openControllers();

private:
	rust::Box<playlist::NowPlaying> m_playing = playlist::now_playing();
	rust::Box<desktop::Desktop> m_state = desktop::desktop();
	rust::Box<playlist::Queue> currentPlaylist = playlist::new_queue();
	rust::Box<desktop::Banners> m_banners;
#ifdef USE_WEBSERVER
	std::string m_webserverMessage = "Trying to connect to webserver";
#endif
};
