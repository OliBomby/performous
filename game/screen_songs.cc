#include "screen_songs.hh"
#include "game.hh"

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
#include "performous-core/src/display.rs.h"

ScreenSongs::ScreenSongs(Game& game, devices::Session& audio, Songs& songs, Database& database):
  Screen(game), m_audio(audio), m_songs(songs), m_database(database) {}

void ScreenSongs::enter() {
	m_songs.setFilter(m_picker->search());
	m_audio.fade_music(*config.live);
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
	m_art->reload(TextRenderer{});
}

void ScreenSongs::exit() {
	m_art->clear();
	m_picker->stop_preview();
	m_previewSong.reset();
}

struct ScreenSongs::Controls final: browser::Controls {
	ScreenSongs& screen;
	Game& game;
	explicit Controls(ScreenSongs& s): screen(s), game(s.getGame()) {}
	playlist::Queue const& queue() const noexcept override { return game.getCurrentPlayList(); }
	void load_error() override { game.dialog(_("Song load status is error. Please check what's wrong with it.")); }
	bool assign_next() override {
		auto& stage = dynamic_cast<ScreenSing&>(*game.getScreen("Sing"));
		auto next = queue().take(0);
		if (!next) return false;
		stage.setSong(std::move(next));
		return true;
	}
	void activate(rust::Str name) override { game.activateScreen(std::string(name)); }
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
		screen.m_art->preview_media().clear();
		screen.m_previewSong = std::move(song);
	}
	bool suppress_center() const override { return config["audio/suppress_center_channel"].b(); }
	bool videos_enabled() const override { return config["graphic/video"].b(); }
	void background(rust::Slice<std::uint8_t const> path) override {
		try { screen.m_art->preview_media().load_picture(TextRenderer{}, path); }
		catch (std::exception const&) {}
	}
	void start_video() override { screen.m_art->preview_media().open_movie(TextRenderer{}, preview_chart()); }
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

void ScreenSongs::prepare() {
	try { m_art->prepare_media(m_audio.output(), TextRenderer{}); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenSongs::draw() {
	update();
	auto& game = getGame();
	browser::Frame frame{m_songs.view(), m_audio.output(), game.getCurrentPlayList(),
		m_database.book(), catalog::locale(), profiles::resources()};
	try { m_picker->paint(frame, TextRenderer{}, game.getWindow(), *m_art); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
