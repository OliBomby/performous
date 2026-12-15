#include "screen_songs.hh"
#include "game.hh"
#include "graphic/color_trans.hh"
#include "graphic/transform.hh"

#include "audio.hh"
#include "configuration.hh"
#include "assets.hh"
#include "database.hh"
#include "i18n.hh"
#include "log.hh"
#include "screen_sing.hh"
#include "songs.hh"
#include "opengl_text.hh"
#include "util.hh"
#include "performous-core/src/playlist.rs.h"
#include "graphic/video_driver.hh"

#include <optional>

ScreenSongs::ScreenSongs(Game& game, devices::Session& audio, Songs& songs, Database& database):
  Screen(game), m_audio(audio), m_songs(songs), m_database(database) {}

void ScreenSongs::enter() {
	m_songs.setFilter(m_picker->search());
	fadeMusic(m_audio);
	m_picker->enter({
		_("Sorry, no songs match the search!"), _("Sorry, no songs match the filter!"),
		_("No songs found!"), _("Visit performous.org for free songs"),
		_("<type in to search>"), _("songs"), _("options"), _("sort order: "), _("type filter: "),
		_("hiscores"), _("jukebox mode"), _("start a playlist with this song!"), _("open the playlist menu"),
		{_("show all songs"), _("has dance"), _("has vocals"), _("has duet"), _("has guitar"),
		 _("drums or keytar"), _("full band")},
		{_("random order"), _("sorted by song"), _("sorted by artist"), _("sorted by edition"),
		 _("sorted by genre"), _("sorted by path"), _("sorted by language"), _("sorted by score"),
		 _("sort by most sung"), _("sort by file time"), _("sorted by creator")},
		{_("Play"), _("Shuffle"), _("View playlist"), _("Clear playlist"), _("Back")}
	});
	reloadGL();
}

void ScreenSongs::reloadGL() {
	theme = std::make_unique<notegraph::SongsTheme>(notegraph::songs_theme(TextRenderer{}));
	m_menuTheme = std::make_unique<notegraph::InstrumentMenuTheme>(notegraph::instrument_menu_theme(TextRenderer{}));
	m_songbg_default = std::make_unique<Texture>(findFile("songs_bg_default.svg"));
	m_songbg_ground = std::make_unique<Texture>(findFile("songs_bg_ground.svg"));
	m_covers.reload();
	m_instrumentList = std::make_unique<Texture>(findFile("instruments.svg"));
}

void ScreenSongs::exit() {
	m_covers.clear();
	m_menuTheme.reset();
	m_instrumentList.reset();
	theme.reset();
	m_video.reset();
	m_songbg.reset();
	m_songbg_default.reset();
	m_songbg_ground.reset();
	m_picker->stop_preview();
	m_previewSong.reset();
}

struct ScreenSongs::Controls final: browser::Controls {
	ScreenSongs& screen;
	Game& game;
	playlist::Queue const& queue;

	explicit Controls(ScreenSongs& s): screen(s), game(s.getGame()), queue(game.getCurrentPlayList()) {}
	std::size_t queue_size() const override { return queue.size(); }
	void append(SongPtr song) override { queue.push(std::move(song)); }
	void load_error() override { game.dialog(_("Song load status is error. Please check what's wrong with it.")); }
	void start_queue() override {
		auto& stage = dynamic_cast<ScreenSing&>(*game.getScreen("Sing"));
		if (auto next = queue.take(0)) {
			stage.setSong(next);
			game.activateScreen("Sing");
		}
	}
	void shuffle() override { queue.shuffle(); }
	void clear_queue() override { queue.clear(); }
	void selected_option(rust::Str name) override {
		SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", std::string(name));
	}
	void activate(rust::Str name) override {
		if (name == "Playlist") SpdLogger::debug(LogSystem::LOGGER, "Entering screen=Playlist...");
		game.activateScreen(std::string(name));
	}
	void save_order() override { writeConfig(game, false); }
	void logo(bool show) override { game.showLogo(show); }
	bool has_preview() const noexcept override { return bool(screen.m_previewSong); }
	library::Chart& preview_chart() override {
		if (!screen.m_previewSong) throw std::logic_error("No active song preview");
		return *screen.m_previewSong;
	}
	void load_notes(SongPtr const& song) override {
		if (!song) throw std::logic_error("No song to load");
		loadSong(*song, library::LoadPass::Notes);
	}
	void replace_media(SongPtr song) override {
		screen.m_songbg.reset();
		screen.m_video.reset();
		screen.m_previewSong = std::move(song);
	}
	bool suppress_center() const override { return config["audio/suppress_center_channel"].b(); }
	bool videos_enabled() const override { return config["graphic/video"].b(); }
	void background(rust::Slice<std::uint8_t const> path) override {
		try { screen.m_songbg = std::make_unique<Texture>(assets::path(path)); }
		catch (std::exception const&) {}
	}
	void start_video() override { screen.m_video = std::make_unique<Video>(preview_chart()); }
};

void ScreenSongs::manageEvent(input::Action const& event) {
	Controls host(*this);
	try { m_songs.control(*m_picker, event, host, m_audio.output()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSongs::screenInput(desktop::ScreenInput const& event) {
	if (m_songs.keyInput(*m_picker, event)) writeConfig(getGame(), false);
}

void ScreenSongs::update() {
	Controls host(*this);
	try { m_songs.preview(*m_picker, host, m_audio.output()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

// These objects borrow the window and the current song list for one call.
// Restore transforms even if a texture upload or a text draw throws.
struct ScreenSongs::Painter final: browser::Painter {
	ScreenSongs& screen;
	Window& window;
	std::optional<Transform> backdropTransform;
	std::shared_ptr<playlist::Snapshot const> playlist;
	std::optional<ColorTrans> queueTint;

	explicit Painter(ScreenSongs& s): screen(s), window(s.getGame().getWindow()) {}

	browser::Frame frame() const noexcept override {
		auto& songs = screen.m_songs;
		return {static_cast<std::size_t>(songs.currentId()), songs.size(), virtH(),
			bool(screen.m_songbg), bool(screen.m_video), songs.typeNum(), songs.sortNum()};
	}
	library::Chart const& chart() const override { return screen.m_songs.current(); }
	playback::Output const& output() const noexcept override { return screen.m_audio.output(); }
	double video_delay() const override { return config["audio/video_delay"].f(); }
	void prepare_video(double time) override {
		if (screen.m_video) screen.m_video->prepare(time);
	}
	void begin_media() override { backdropTransform.emplace(window, farTransform()); }
	void default_layer() override { screen.m_songbg_default->draw(window); }
	browser::ImageSize image_size() const override {
		return {screen.m_songbg->width(), screen.m_songbg->dimensions.aspect};
	}
	void image(browser::Background const& bg) override {
		auto& texture = *screen.m_songbg;
		if (bg.zoom) {
			Transform sc(window, display::scale(bg.scale, bg.scale, bg.scale));
			texture.draw(window);
		} else {
			texture.draw(window, texture.dimensions, textures::Uv{bg.left, 0.0f, bg.right, 5.0f});
		}
	}
	void video(double time) override { screen.m_video->render(window, time); }
	void end_media() noexcept override { backdropTransform.reset(); }
	void ground() override {
		screen.m_songbg_ground->draw(window);
		screen.theme->bg->draw(window);
	}
	void cover(std::size_t index, display::Matrix const& matrix, float c) override {
		Texture& s = screen.m_covers.get(*screen.m_songs[index]);
		Transform trans(window, matrix);
		ColorTrans tint(window, Color(c, c, c));
		s.dimensions.middle(0.0f).screen_center(0.0f).bottom_at(0.0f).fit_inside(0.17f, 0.17f);
		s.draw(window);
		Transform mirror(window, display::scale(1.0f, -1.0f, 1.0f));
		ColorTrans reflection(window, Color::alpha(0.4f));
		s.draw(window);
	}
	std::size_t begin_queue(float c) override {
		playlist = screen.getGame().getCurrentPlayList().snapshot();
		queueTint.emplace(window, Color(c, c, c));
		return playlist->items.size();
	}
	void queued(std::size_t index, display::Matrix const& matrix) override {
		Texture& s = screen.m_covers.get(*playlist->items.at(index).song);
		Transform trans(window, matrix);
		s.dimensions.middle(0.0f).screen_bottom(-0.06f).fit_inside(0.08f, 0.08f);
		s.draw(window);
	}
	void end_queue() noexcept override {
		queueTint.reset();
		playlist.reset();
	}
	bool queue_empty() const override { return screen.getGame().getCurrentPlayList().empty(); }
	rust::String scores() const override {
		return screen.m_database.scorePanel(screen.m_songs.currentPtr(), nativeText(config["game/datetime_format"].selected_option()));
	}
	void jukebox_art() override {
		auto& texture = screen.m_covers.load(chart().cover);
		if (texture.empty()) return;
		browser::jukebox_cover(texture.dimensions, screen.theme->song.dimensions, virtH());
		texture.draw(window);
	}
	void title(Text text) override { screen.theme->song.draw_bytes(TextRenderer{}, window, text); }
	void order_label(Text text) override { screen.theme->order.draw_bytes(TextRenderer{}, window, text); }
	void instruments(rust::Slice<textures::Vertex const> vertices) override {
		UseTexture tex(window, *screen.m_instrumentList);
		glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}
	void high_scores(Text text) override { screen.theme->hiscores.draw_bytes(TextRenderer{}, window, text); }
	void popup(rust::Slice<rust::String const> titles, std::size_t selected) override {
		MenuOverlay panel(window, *screen.m_menuTheme);
		screen.m_menuWidth = menus::paint_titles(panel, screen.m_menuWidth, titles, selected);
	}
};

void ScreenSongs::prepare() {
	Painter painter(*this);
	try { m_picker->prepare_media(painter); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSongs::draw() {
	update();
	Painter painter(*this);
	try { m_picker->paint(painter); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
