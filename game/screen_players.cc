#include "screen_players.hh"
#include "song.hh"
#include "assets.hh"

#include "game.hh"
#include "configuration.hh"
#include "audio.hh"
#include "database.hh"
#include "fs.hh"
#include "util.hh"
#include "opengl_text.hh"
#include "graphic/color_trans.hh"
#include "i18n.hh"
#include "controllers.hh"

ScreenPlayers::ScreenPlayers(Game& game, devices::Session& audio, Database& database):
  Screen(game), m_audio(audio), m_database(database) {}

void ScreenPlayers::enter() {
	m_score = sing::player_score(TextRenderer{}, m_song->vocals, config["game/notegraphscalingmode"].ui());
	theme = std::make_unique<notegraph::SongsTheme>(notegraph::songs_theme(TextRenderer{}));
	m_emptyCover = std::make_unique<Texture>(findFile("no_player_image.svg"));
	fadeMusic(m_audio);
	m_entry->localize({
		_("No Players found!"), _("Enter a name to create a new player."),
		_("Press enter to create player!"), _("No players worth mentioning!"),
		_("Change player with arrow keys."), _("Name:"),
		_("Type text to filter or create a new player."), _("Search Text:")
	});
	m_entry->start(config["game/highscore_timeout"].ui(), m_database.m_book->players());
	if (!m_database.reachedHiscore(m_song)) {
		getGame().activateScreen("Playlist");
	}
}

void ScreenPlayers::exit() {
	m_score.reset();

	m_covers.clear();
	m_emptyCover.reset();
	theme.reset();
	m_database.save();
}

struct ScreenPlayers::Host final: profiles::EntryHost {
	ScreenPlayers& screen;
	Window& window;
	Texture* image = nullptr;

	explicit Host(ScreenPlayers& s): screen(s), window(s.getGame().getWindow()) {}
	profiles::Profiles& players() override { return screen.m_database.m_book->players(); }
	void activate(rust::Str name) override { screen.getGame().activateScreen(std::string(name)); }
	void pause() override { screen.m_audio.toggle_pause(); }
	bool submit(profiles::ScoreEntry& entry) override { return screen.m_database.submit(screen.m_song, entry); }
	void background() override { screen.theme->bg->draw(window); }
	textures::Layout portrait(rust::Slice<std::uint8_t const> path) override {
		image = &screen.cover(assets::path(path));
		return image->dimensions;
	}
	void draw_pair(textures::Layout const& front, textures::Layout const& mirror, textures::Uv uv, float alpha) override {
		if (!image) throw std::logic_error("No player portrait selected");
		image->dimensions = front;
		image->draw(window);
		image->dimensions = mirror;
		image->tex = uv;
		ColorTrans reflection(window, Color::alpha(alpha));
		image->draw(window);
		image->tex = fullTexture;
	}
	void labels(Text song, Text order) override {
		screen.theme->song.draw_bytes(TextRenderer{}, window, song);
		screen.theme->order.draw_bytes(TextRenderer{}, window, order);
	}
	void score() override { (*screen.m_score)->draw(TextRenderer{}, window, *screen.m_database.cur, screen.m_song->vocals); }
};

void ScreenPlayers::manageEvent(input::Action const& event) {
	Host host(*this);
	try { m_entry->dispatch(host, profiles::resources(), event.button, !m_database.scores->rows().empty()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPlayers::screenInput(desktop::ScreenInput const& event) {
	m_entry->type_name(m_database.m_book->players(), profiles::resources(), event.text, event.backspace);
}

Texture& ScreenPlayers::cover(fs::path const& path) {
	if (path.empty()) return *m_emptyCover;
	auto it = m_covers.find(path);
	if (it == m_covers.end()) it = m_covers.emplace(path, std::make_unique<Texture>(path)).first;
	return *it->second;
}

void ScreenPlayers::draw() {
	Host host(*this);
	try { m_entry->draw(host, m_database.m_book->players(), *m_database.scores, profiles::resources()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
