#include "menu.hh"
#include "audio.hh"
#include "controllers.hh"
#include "database.hh"
#include "game.hh"
#include "i18n.hh"
#include "opengl_text.hh"
#include "songs.hh"
#include "screen_sing.hh"
#include "performous-core/src/browser.rs.h"
#include "webcam.hh"
#include "performous-core/src/playlist.rs.h"
#include <cstdlib>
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

#if 0 // Translation keys selected by the Rust playlist.
_("Continue") _("Continue playing")
_("Add songs") _("Open the song browser to add more songs")
_("Shuffle") _("Randomize the order of the playlist")
_("Clear and exit") _("Remove all the songs from the list")
_("Start the song already!")
_("Play first") _("Ignore the playlist's order and play this song first")
_("Remove") _("Remove this song from the list")
_("Move up") _("Move this song up the list")
_("Move down") _("Move this song down the list")
_("Back") _("Back to playlist viewer")
_("View more options")
_("Initializing webcam...") _("Loading song timestamps...")
#endif

#if 0 // Translation keys selected by the Rust song browser.
_("Sorry, no songs match the search!") _("Sorry, no songs match the filter!")
_("No songs found!") _("Visit performous.org for free songs")
_("<type in to search>") _("songs") _("options") _("sort order: ") _("type filter: ")
_("hiscores") _("jukebox mode") _("start a playlist with this song!") _("open the playlist menu")
_("show all songs") _("has dance") _("has vocals") _("has duet") _("has guitar")
_("drums or keytar") _("full band")
_("random order") _("sorted by song") _("sorted by artist") _("sorted by edition")
_("sorted by genre") _("sorted by path") _("sorted by language") _("sorted by score")
_("sort by most sung") _("sort by file time") _("sorted by creator")
_("Play") _("Shuffle") _("View playlist") _("Clear playlist") _("Back")
#endif

class ScreenPanels final: public Screen, private menus::PanelHost, private devices::Panel,
                          private profiles::EntryHost, private playlist::ScreenHost,
                          private browser::PickerHost, private browser::Controls {
	Game& game;
	Songs& songs;
	Database& database;
	assets::Backgrounds& backgrounds;
	SongPtr song;
	MenuSettings menu;
	TextRenderer renderer;
	std::unique_ptr<browser::SongAccess> access;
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

	browser::PickerHost& picker_host() noexcept override { return *this; }
	browser::PickerFrame browse() override {
		if (!access) access = songs.makeAccess();
		return {songs.editable(), *access, *this, game.getAudio(), catalog::locale(), profiles::resources()};
	}
	notegraph::Painter const& painter() const override { return renderer; }
	void load_error() override { game.dialog(_("Song load status is error. Please check what's wrong with it.")); }
	bool assign_next() override {
		auto& stage = dynamic_cast<ScreenSing&>(*game.getScreen("Sing"));
		auto next = queue().take(0);
		if (!next) return false;
		stage.setSong(std::move(next));
		return true;
	}
	void save_order() override { writeConfig(game, false); }
	void logo(bool show) override { game.showLogo(show); }
	void load_notes(SongPtr const& song) override {
		if (!song) throw std::logic_error("No song to load");
		loadSong(*song, library::LoadPass::Notes);
	}

	playlist::ScreenHost& playlist_host() noexcept override { return *this; }
	playlist::Queue const& queue() const noexcept override { return game.getCurrentPlayList(); }
	void progress(rust::Str message, float value) override { game.loading(_(std::string(message)), value); }
	bool camera(playlist::Art& art) override {
		if (!Webcam::enabled()) return false;
		art.media().open_camera(TextRenderer{});
		return true;
	}
	settings::Registry const& settings() const noexcept override { return *config.live; }
	void graphics(playlist::Art& art) override { art.reload(TextRenderer{}); }
	void release_theme(playlist::Art& art) noexcept override { art.clear(); }
	void release_sources(playlist::Art& art) noexcept override { art.media().clear(); }
	double duration(SongPtr const& song) const override { return song->duration_seconds(); }
	rust::String translate(rust::Str key) const override { return _(std::string(key)); }
	void toggle_pause() override { game.getAudio().toggle_pause(); }
	bool has_stage() const override { return dynamic_cast<ScreenSing*>(game.getScreen("Sing")) != nullptr; }
	std::size_t reset_filter() override {
		songs.setFilter("");
		return songs.size();
	}
	std::uint32_t random_index() const noexcept override { return std::rand(); }
	SongPtr pick(std::size_t index) const override { return songs[index]; }
	void set_song(SongPtr song) override { dynamic_cast<ScreenSing&>(*game.getScreen("Sing")).setSong(std::move(song)); }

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
		try { view->enter(*this, renderer, portaudio::apis(), configLabels(), reload); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}

public:
	ScreenPanels(Game& owner, Songs& library, Database& scores, assets::Backgrounds& images, desktop::ScreenKind kind):
	  Screen(owner), game(owner), songs(library), database(scores), backgrounds(images), menu(owner, owner.getAudio()),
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
	void prepare() override {
		try { view->prepare(game.getAudio(), renderer); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
	void draw() override {
		std::optional<glutil::GLErrorChecker> check;
		if (view->is_intro()) check.emplace("ScreenIntro::draw()");
		try { view->draw(*this, renderer, game.getWindow(), backgrounds); }
		catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
	}
};

std::unique_ptr<Screen> makePanel(Game& game, Songs& songs, Database& database, assets::Backgrounds& images, desktop::ScreenKind kind) {
	return std::make_unique<ScreenPanels>(game, songs, database, images, kind);
}

void selectPlayerSong(Game& game, SongPtr song) {
	dynamic_cast<ScreenPanels&>(*game.getScreen("Players")).setSong(std::move(song));
}
