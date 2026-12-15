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
#include "screen_playlist.hh"
#include "songs.hh"
#include "theme.hh"
#include "util.hh"
#include "playlist.hh"
#include "graphic/video_driver.hh"

#include <optional>

ScreenSongs::ScreenSongs(Game& game, Audio& audio, Songs& songs, Database& database):
  Screen(game), m_audio(audio), m_songs(songs), m_database(database) {}

void ScreenSongs::enter() {
	m_songs.setFilter(m_picker->search());
	m_audio.fadeout(getGame());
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
	theme = std::make_unique<ThemeSongs>();
	m_menuTheme = std::make_unique<ThemeInstrumentMenu>();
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

void ScreenSongs::manageEvent(input::Action const& event) {
	using browser::Action;
	auto command = m_songs.control(*m_picker, event, getGame().getCurrentPlayList().isEmpty());
	switch (command.action) {
		case Action::Idle: break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::PlayQueue:
		case Action::Shuffle:
		case Action::ClearQueue:
		case Action::Back: {
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}",
				std::string(m_picker->playlist_titles().at(static_cast<std::size_t>(command.amount))));
			auto& queue = getGame().getCurrentPlayList();
			if (command.action == Action::PlayQueue) {
				queue.addSong(m_songs.currentPtr());
				sing();
			} else if (command.action == Action::Shuffle) queue.shuffle();
			else if (command.action == Action::ClearQueue) queue.clear();
			break;
		}
		case Action::ViewQueue:
			SpdLogger::debug(LogSystem::LOGGER, "Entering screen=Playlist...");
			getGame().activateScreen("Playlist");
			break;
		case Action::Sort: writeConfig(getGame(), false); break;
		case Action::Seek: m_audio.seek(command.amount); break;
		case Action::Play: if (addSong()) sing(); break;
		case Action::Queue: addSong(); break;
		case Action::Intro: getGame().activateScreen("Intro"); break;
		default: break;
	}
}

void ScreenSongs::screenInput(desktop::ScreenInput const& event) {
	if (m_songs.keyInput(*m_picker, event)) writeConfig(getGame(), false);
}

void ScreenSongs::update() {
	getGame().showLogo(!m_picker->jukebox());
	if (m_previewSong) m_picker->collect_beats(m_previewSong->chart);
	auto change = m_songs.preview(*m_picker, m_audio.output());
	if (!change.replace) return;
	auto const& song = change.song;
	if (change.notes) song->loadNotes();
	m_songbg.reset();
	m_video.reset();
	m_previewSong = song;
	if (!song) {
		m_audio.playMusic(getGame(), library::Music{}, true, 1.);
		return;
	}
	m_audio.playPreview(*m_picker, song->chart);
	auto background = song->chart.preview_background();
	if (!background.empty()) try { m_songbg = std::make_unique<Texture>(assets::path(background)); } catch (std::exception const&) {}
	if (!song->chart.video.bytes.empty() && config["graphic/video"].b()) m_video = std::make_unique<Video>(song->chart);
}

bool ScreenSongs::addSong() {
	auto& pl = getGame().getCurrentPlayList();
	auto song = m_songs.currentPtr();
	if (!song) return false;
	if (song->chart.status != library::LoadStatus::ParserError) {
		pl.addSong(song);
	}
	else {
		getGame().dialog(_("Song load status is error. Please check what's wrong with it."));
	}
	auto size = pl.size();

	return size == 1;
}

void ScreenSongs::sing() {
	ScreenSing& ss = dynamic_cast<ScreenSing&>(*getGame().getScreen("Sing"));
	if (auto next = getGame().getCurrentPlayList().getNext()) {
		ss.setSong(next);
		getGame().activateScreen("Sing");
	}
}

// These objects borrow the window and the current song list for one call.
// Restore transforms even if a texture upload or a text draw throws.
struct ScreenSongs::Painter final: browser::Painter {
	ScreenSongs& screen;
	Window& window;
	std::optional<Transform> backdropTransform;
	std::shared_ptr<PlayList::SongList const> playlist;
	std::optional<ColorTrans> queueTint;

	explicit Painter(ScreenSongs& s): screen(s), window(s.getGame().getWindow()) {}

	browser::Frame frame() const noexcept override {
		auto& songs = screen.m_songs;
		return {static_cast<std::size_t>(songs.currentId()), songs.size(), virtH(),
			bool(screen.m_songbg), bool(screen.m_video), songs.typeNum(), songs.sortNum()};
	}
	library::Chart const& chart() const override { return screen.m_songs.current().chart; }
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
		screen.theme->bg.draw(window);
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
		return playlist->size();
	}
	void queued(std::size_t index, display::Matrix const& matrix) override {
		Texture& s = screen.m_covers.get(*playlist->at(index));
		Transform trans(window, matrix);
		s.dimensions.middle(0.0f).screen_bottom(-0.06f).fit_inside(0.08f, 0.08f);
		s.draw(window);
	}
	void end_queue() noexcept override {
		queueTint.reset();
		playlist.reset();
	}
	bool queue_empty() const override { return screen.getGame().getCurrentPlayList().isEmpty(); }
	rust::String scores() const override {
		return screen.m_database.scorePanel(screen.m_songs.currentPtr(), config["game/datetime_format"].so());
	}
	void jukebox_art() override {
		auto& texture = screen.m_covers.load(chart().cover);
		if (texture.empty()) return;
		browser::jukebox_cover(texture.dimensions, screen.theme->song.dimensions, virtH());
		texture.draw(window);
	}
	void title(Text text) override { screen.theme->song.drawBytes(window, text); }
	void order_label(Text text) override { screen.theme->order.drawBytes(window, text); }
	void instruments(rust::Slice<textures::Vertex const> vertices) override {
		UseTexture tex(window, *screen.m_instrumentList);
		glutil::drawVertices(GL_TRIANGLES, vertices.data(), static_cast<GLsizei>(vertices.size()));
	}
	void high_scores(Text text) override { screen.theme->hiscores.drawBytes(window, text); }
	void popup(rust::Slice<rust::String const> titles, std::size_t selected) override {
		drawMenuOverlay(window, *screen.m_menuTheme, screen.m_menuDimensions, titles.size(),
			selected, {}, [&](std::size_t i) { return std::string(titles[i]); });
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
