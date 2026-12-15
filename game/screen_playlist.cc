#include "screen_playlist.hh"
#include "game.hh"
#include "menu.hh"
#include "screen_sing.hh"
#include "performous-core/src/playlist.rs.h"
#include "opengl_text.hh"
#include "util.hh"
#include "i18n.hh"

#include "graphic/text_renderer.hh"
#include <cstdlib>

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

struct ScreenPlaylist::Host final: playlist::ScreenHost {
	ScreenPlaylist& screen;
	Game& game;
	explicit Host(ScreenPlaylist& s): screen(s), game(s.getGame()) {}
	playlist::Queue const& queue() const noexcept override { return game.getCurrentPlayList(); }
	void progress(rust::Str message, float value) override { game.loading(_(std::string(message)), value); }
	bool camera() override {
		if (!config["graphic/webcam"].b() || !Webcam::enabled()) return false;
		screen.m_cam = std::make_unique<Webcam>(game.getWindow(), config["graphic/webcamid"].ui());
		return true;
	}
	bool autoplay() const override { return config["game/autoplay"].b(); }
	void graphics() override { screen.reloadGL(); }
	void release_theme() noexcept override { screen.m_art->clear(); }
	void release_sources() noexcept override { screen.m_background.reset(); screen.m_cam.reset(); }
	double duration(SongPtr const& song) const override { return song->duration_seconds(); }
	std::uint32_t timeout() const override { return config["game/playlist_screen_timeout"].ui(); }
	rust::String translate(rust::Str key) const override { return _(std::string(key)); }
	void toggle_pause() override { screen.m_audio.toggle_pause(); }
	bool has_stage() const override { return dynamic_cast<ScreenSing*>(game.getScreen("Sing")) != nullptr; }
	std::size_t reset_filter() override {
		screen.m_songs.setFilter("");
		return screen.m_songs.size();
	}
	std::uint32_t random_index() const noexcept override { return std::rand(); }
	SongPtr pick(std::size_t index) const override { return screen.m_songs[index]; }
	void set_song(SongPtr song) override { dynamic_cast<ScreenSing&>(*game.getScreen("Sing")).setSong(std::move(song)); }
	void activate(rust::Str name) override { game.activateScreen(std::string(name)); }
	void background() override {
		auto& image = screen.m_background;
		if (!image || image->empty()) {
			auto path = screen.m_backgrounds.getRandom();
			if (!path.empty()) image = std::make_unique<Texture>(path);
		}
		if (image) image->draw(game.getWindow());
	}
	void webcam() override {
		if (screen.m_cam && config["graphic/webcam"].b()) screen.m_cam->render();
	}
	void menu(playlist::MenuFrame const& frame) override {
		screen.m_art->menu(TextRenderer{}, game.getWindow(), frame);
	}
	void covers(playlist::Snapshot const& songs, playlist::Covers const& positions) override {
		screen.m_art->covers(TextRenderer{}, game.getWindow(), songs, positions);
	}
};

ScreenPlaylist::ScreenPlaylist(Game& game, devices::Session& audio, Songs& songs, Backgrounds& bgs):
	Screen(game), m_audio(audio), m_songs(songs), m_backgrounds(bgs)
{}

void ScreenPlaylist::enter() {
	Host host(*this);
	m_viewer->start(host);
}

void ScreenPlaylist::reloadGL() {
	m_art->reload(TextRenderer{});
}

void ScreenPlaylist::exit() {
	Host host(*this);
	m_viewer->leave(host);
}

void ScreenPlaylist::manageEvent(input::Action const& event) {
	Host host(*this);
	m_viewer->dispatch(host, event.button, event.menu);
}

void ScreenPlaylist::draw() {
	Host host(*this);
	m_viewer->draw(host);
}
