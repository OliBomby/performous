#include "menu.hh"
#include "audio.hh"
#include "controllers.hh"
#include "database.hh"
#include "game.hh"
#include "i18n.hh"
#include "opengl_text.hh"
#include "songs.hh"
#include <SDL_timer.h>
#include <optional>

#if 0 // Translation keys used in the Rust panels
_("Perform") _("Start performing!")
_("Practice") _("Check your skills or test the microphones.")
_("Configure") _("Configure audio and game options.")
_("Quit") _("Leave the game.")
_("Ctrl + S to save, Ctrl + R to reset defaults")
_("No playback devices could be used.\n") _("\nPlease configure some before playing.")
_("Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults")
_("For advanced device configuration, use command line parameter --audio (use --audiohelp for details).")
_("Hide hidden folders") _("Show hidden folders")
_("Add this folder") _("Add current folder to song folders")
_("Remove this folder") _("Remove current folder from song folders")
_("..") _("Go to parent folder") _("Open folder")
_("No Players found!") _("Enter a name to create a new player.")
_("Press enter to create player!") _("No players worth mentioning!")
_("Change player with arrow keys.") _("Name:")
_("Type text to filter or create a new player.") _("Search Text:")
#endif

class ScreenPanels final: public Screen, private menus::PanelHost, private devices::Panel, private profiles::EntryHost {
	Game& game;
	Songs& songs;
	Database& database;
	SongPtr song;
	MenuSettings menu;
	rust::Box<menus::PanelScreen> view;

	menus::Preferences& options() noexcept override { return menu; }
	devices::Panel& devices_panel() noexcept override { return *this; }
	menus::PracticeAccess practice_access() noexcept override {
		return {game.runtime(), game.controllers->router(), game.getAudio()};
	}
	void rescan() override { songs.reload(); }
	desktop::Banners& banners() noexcept override { return game.banners(); }
	devices::Session const& audio() const noexcept override { return game.getAudio(); }
	std::uint32_t ticks() const noexcept override { return SDL_GetTicks(); }
	rust::Vec<std::uint8_t> status_text() override {
		rust::Vec<std::uint8_t> bytes;
#ifdef USE_WEBSERVER
		auto message = game.subscribeWebserverMessages();
		auto text = std::string(_("Webserver active!\n connect to this computer\nusing: ")) + message;
		bytes.reserve(text.size());
		for (auto ch : text) bytes.push_back(ch);
#endif
		return bytes;
	}

	profiles::EntryHost& entry_host() noexcept override { return *this; }
	profiles::EntryFrame entry_frame() override {
		if (!song) throw std::logic_error("Missing song for player selection");
		return {*database.m_data, profiles::resources(), song->vocals, game.getAudio()};
	}
	bool qualifies() const override { return database.reachedHiscore(song); }
	void save_scores() override { database.save(); }
	bool submit(profiles::ScoreEntry& entry) override { return database.submit(song, entry); }
	void activate(rust::Str name) override { game.activateScreen(std::string(name)); }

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
	ScreenPanels(Game& owner, Songs& library, Database& scores, desktop::ScreenKind kind):
	  Screen(owner), game(owner), songs(library), database(scores), menu(owner, owner.getAudio()),
	  view(menus::panel_screen(kind, TextRenderer{})) {}

	void setSong(SongPtr next) { song = std::move(next); }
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
		std::optional<glutil::GLErrorChecker> check;
		if (view->is_intro()) check.emplace("ScreenIntro::draw()");
		try { view->draw(*this, TextRenderer{}, game.getWindow()); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
};

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, Database& database, desktop::ScreenKind kind) {
	return std::make_unique<ScreenPanels>(game, songs, database, kind);
}

void selectPlayerSong(Game& game, SongPtr song) {
	dynamic_cast<ScreenPanels&>(*game.getScreen("Players")).setSong(std::move(song));
}
