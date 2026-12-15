#include "screen_players.hh"
#include "song.hh"
#include "assets.hh"

#include "game.hh"
#include "configuration.hh"
#include "audio.hh"
#include "database.hh"
#include "fs.hh"
#include "util.hh"
#include "layout_singer.hh"
#include "theme.hh"
#include "i18n.hh"
#include "controllers.hh"

ScreenPlayers::ScreenPlayers(Game &game, std::string const& name, Audio& audio, Database& database):
  Screen(game, name), m_audio(audio), m_database(database) {}

void ScreenPlayers::enter() {
	m_layout_singer = std::make_unique<LayoutSinger>(m_song->getVocalTrack(0u), m_database);
	theme = std::make_unique<ThemeSongs>();
	m_emptyCover = std::make_unique<Texture>(findFile("no_player_image.svg"));
	m_audio.fadeout(getGame());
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
	m_layout_singer.reset();

	m_covers.clear();
	m_emptyCover.reset();
	theme.reset();
	m_database.save();
}

void ScreenPlayers::manageEvent(input::Action const& event) {
	using Action = profiles::Action;
	auto action = m_entry->control(event.button, m_database.m_book->players(), profiles::resources(), !m_database.scores->rows().empty());
	switch (action) {
		case Action::Idle: break;
		case Action::Songs: getGame().activateScreen("Songs"); break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::Create:
		case Action::Save:
			if (!m_database.submit(m_song, *m_entry)) getGame().activateScreen("Playlist");
			break;
	}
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
	auto& players = m_database.m_book->players();
	auto& window = getGame().getWindow();
	theme->bg.draw(window);
	m_entry->prepare_entry(players, *m_database.scores, profiles::resources());
	auto const& view = m_entry->entry_view();
	for (std::size_t i = 0; i < view.avatars.count; ++i) {
		auto const& avatar = view.avatars.items[i];
		auto& image = cover(assets::path(players.picture(avatar.index)));
		avatar.place(image.dimensions);
		image.draw(window);
		image.tex = avatar.reflect(image.dimensions);
		ColorTrans reflection(window, Color::alpha(0.4f));
		image.draw(window);
		image.tex = fullTexture;
	}
	theme->song.draw(window, std::string(view.song));
	theme->order.draw(window, std::string(view.order));
	if (m_entry->expired()) {
		getGame().activateScreen("Playlist");
		return;
	}
	m_layout_singer->drawScore(window, LayoutSinger::PositionMode::TOP);
}
