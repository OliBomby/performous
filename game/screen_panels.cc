#include "menu.hh"
#include "audio.hh"
#include "controllers.hh"
#include "game.hh"
#include "i18n.hh"
#include "opengl_text.hh"
#include "songs.hh"

#if 0 // Translation keys used in the Rust audio device screen
_("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults")
_("For advanced device configuration, use command line parameter --audio (use --audiohelp for details).")
_("Hide hidden folders") _("Show hidden folders")
_("Add this folder") _("Add current folder to song folders")
_("Remove this folder") _("Remove current folder from song folders")
_("..") _("Go to parent folder") _("Open folder")
#endif

namespace {
class ScreenPanels final: public Screen, private menus::PanelHost, private devices::Panel {
	Game& game;
	Songs& songs;
	MenuSettings settings;
	rust::Box<menus::PanelScreen> view;

	menus::Preferences& options() noexcept override { return settings; }
	devices::Panel& devices_panel() noexcept override { return *this; }
	menus::PracticeAccess practice_access() noexcept override {
		return {game.runtime(), game.controllers->router(), game.getAudio()};
	}
	void rescan() override { songs.reload(); }

	void notice(devices::Notice message) override {
		switch (message) {
			case devices::Notice::NoDevices: game.dialog(_("No audio devices found!")); break;
			case devices::Notice::Manual:
				game.dialog(_("It seems you have some manual configurations\nincompatible with this user interface.\nSaving these settings will override\nall existing audio device configuration.\nYour other options changes will be saved too."));
				break;
			case devices::Notice::Failed: game.dialog(_("Some devices failed to open!")); break;
		}
	}
	void intro() override { game.activateScreen("Intro"); }
	void pause() override { game.getAudio().toggle_pause(); }
	settings::Item& preferences() override { return config["audio/devices"]; }
	void write() override { writeConfig(game, false); }
	void restart() override { restartAudio(game.getAudio()); }
	void music() override { game.getAudio().menu_music(*config.live); }
	rust::Slice<devices::Route const> routes() const override { return game.getAudio().inputs().routes(); }

	void open(bool reload) {
		try { view->enter(*this, TextRenderer{}, portaudio::apis(), configLabels(), reload); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}

public:
	ScreenPanels(Game& owner, Songs& library, desktop::ScreenKind kind):
	  Screen(owner), game(owner), songs(library), settings(owner, owner.getAudio()),
	  view(menus::panel_screen(kind, TextRenderer{})) {}

	void enter() override { open(false); }
	void reloadGL() override { open(true); }
	void exit() override { view->leave(*this); }
	void screenInput(desktop::ScreenInput const& event) override {
		try { view->key(*this, event); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
	void manageEvent(input::Action const& event) override {
		try { view->navigate(*this, event); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
	void draw() override {
		try { view->draw(TextRenderer{}, game.getWindow(), game.getAudio()); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
};
}

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, desktop::ScreenKind kind) {
	return std::make_unique<ScreenPanels>(game, songs, kind);
}
