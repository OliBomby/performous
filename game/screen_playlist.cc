#include "screen_playlist.hh"
#include "game.hh"
#include "graphic/transform.hh"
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
	playlist::Queue const& queue;
	std::shared_ptr<playlist::Snapshot const> songs;
	explicit Host(ScreenPlaylist& s): screen(s), game(s.getGame()), queue(game.getCurrentPlayList()) {}
	void progress(rust::Str message, float value) override { game.loading(_(std::string(message)), value); }
	bool camera() override {
		if (!config["graphic/webcam"].b() || !Webcam::enabled()) return false;
		screen.m_cam = std::make_unique<Webcam>(game.getWindow(), config["graphic/webcamid"].ui());
		return true;
	}
	bool autoplay() const override { return config["game/autoplay"].b(); }
	bool empty() const override { return queue.empty(); }
	void graphics() override { screen.reloadGL(); }
	void release_theme() noexcept override { screen.m_menuTheme.reset(); screen.theme.reset(); }
	void release_sources() noexcept override { screen.m_background.reset(); screen.m_cam.reset(); }
	std::size_t snapshot() override {
		songs = queue.snapshot();
		return songs->items.size();
	}
	playlist::TrackInfo track(std::size_t index) override {
		auto& song = *songs->items.at(index).song;
		auto duration = song.duration_seconds();
		return {song.info.artist, song.info.title, duration};
	}
	std::uint32_t timeout() const override { return config["game/playlist_screen_timeout"].ui(); }
	rust::String translate(rust::Str key) const override { return _(std::string(key)); }
	void toggle_pause() override { screen.m_audio.toggle_pause(); }
	void shuffle() override { queue.shuffle(); }
	bool has_stage() const override { return dynamic_cast<ScreenSing*>(game.getScreen("Sing")) != nullptr; }
	SongPtr take_next() override { return queue.take(0); }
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
	void title(rust::Slice<std::uint8_t const> text, float x, menus::Row const& row) override {
		auto& window = game.getWindow();
		auto& theme = *screen.theme;
		if (row.selected) {
			theme.option_selected.dimensions.left_at(x).center(row.y);
			theme.option_selected.draw_bytes(TextRenderer{}, window, text);
		} else {
			theme.options->draw_option(TextRenderer{}, window, text, textures::layout(0).left_at(x).center(row.y), virtH());
		}
	}
	void popup(rust::Slice<menus::Caption const> captions, std::uint32_t selected) override {
		MenuOverlay panel(game.getWindow(), *screen.m_menuTheme);
		screen.m_menuWidth = menus::paint_captions(panel, screen.m_menuWidth, captions, selected);
	}
	bool edited() noexcept override { return queue.take_edit(); }
	void cover(std::size_t index, display::Matrix const& matrix) override {
		auto& window = game.getWindow();
		Texture& image = screen.m_covers.get(*songs->items.at(index).song);
		Transform trans(window, matrix);
		image.dimensions.middle(0.0f).screen_bottom(-0.06f).fit_inside(0.08f, 0.08f);
		image.draw(window);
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
	theme = std::make_unique<notegraph::PlaylistScreenTheme>(notegraph::playlist_screen_theme(TextRenderer{}));
	m_menuTheme = std::make_unique<notegraph::InstrumentMenuTheme>(notegraph::instrument_menu_theme(TextRenderer{}));
	m_covers.reload();
}

void ScreenPlaylist::exit() {
	Host host(*this);
	m_viewer->leave(host);
}

void ScreenPlaylist::manageEvent(input::Action const& event) {
	Host host(*this);
	auto selection = host.queue.dispatch(*m_viewer, event.button, event.menu);
	m_viewer->apply(host, std::move(selection));
}

void ScreenPlaylist::draw() {
	Host host(*this);
	m_viewer->draw(host);
}
