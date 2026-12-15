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

#include <fmt/format.h>

ScreenPlayers::ScreenPlayers(Game &game, std::string const& name, Audio& audio, Database& database):
  Screen(game, name), m_audio(audio), m_database(database) {}

void ScreenPlayers::enter() {
	m_layout_singer = std::make_unique<LayoutSinger>(m_song->getVocalTrack(0u), m_database);
	theme = std::make_unique<ThemeSongs>();
	m_emptyCover = std::make_unique<Texture>(findFile("no_player_image.svg"));
	m_audio.fadeout(getGame());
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
	auto action = m_entry->navigate(event.button, m_database.m_book->players(), !m_database.scores->rows().empty());
	switch (action) {
		case Action::Idle: break;
		case Action::Songs: getGame().activateScreen("Songs"); break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::Create:
			profiles::filter(m_database.m_book->players(), m_entry->search());
			[[fallthrough]];
		case Action::Save: {
			m_database.addHiscore(m_song);
			m_database.scores->advance();
			bool qualifies = m_database.reachedHiscore(m_song);
			if (!m_entry->next_score(qualifies, m_database.m_book->players()))
				getGame().activateScreen("Playlist");
			break;
		}
	}
}

void ScreenPlayers::screenInput(desktop::ScreenInput const& event) {
	if (m_entry->edit(event.text, event.backspace))
		profiles::filter(m_database.m_book->players(), m_entry->search());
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
	std::string song, order;
	using Prompt = profiles::Prompt;
	auto rows = m_database.scores->rows();
	switch (m_entry->prompt(players.count() == 0, !rows.empty())) {
		case Prompt::Empty:
			song = _("No Players found!");
			order = _("Enter a name to create a new player.");
			break;
		case Prompt::NewPlayer:
			song = _("Press enter to create player!");
			order = std::string(m_entry->search()) + "\n";
			break;
		case Prompt::NoScore:
			song = _("No players worth mentioning!");
			break;
		case Prompt::Player: {
			auto const& score = rows.front();
			song = fmt::format("{}\n{}", std::string(score.track), fmt::format(_("You reached {0} points!"), score.score));
			order = fmt::format("{}\n{} {}\n\n", _("Change player with arrow keys."), _("Name:"), std::string(players.current_name()));
			if (m_entry->search().empty()) order += _("Type text to filter or create a new player.");
			else order += fmt::format("{} {}\n", _("Search Text:"), std::string(m_entry->search()));

			auto list = players.avatars();
			for (std::size_t i = 0; i < list.count; ++i) {
				auto const& avatar = list.items[i];
				auto& image = cover(assets::path(players.picture(avatar.index)));
				image.dimensions.middle(avatar.x).bottom_at(avatar.bottom).fit_inside(avatar.size, avatar.size);
				image.draw(window);
				image.dimensions.top_at(avatar.top);
				image.tex = textures::Uv{0, 1, 1, 0};
				ColorTrans reflection(window, Color::alpha(0.4f));
				image.draw(window);
				image.tex = fullTexture;
			}
			break;
		}
	}
	theme->song.draw(window, song);
	theme->order.draw(window, order);
	if (m_entry->expired()) {
		getGame().activateScreen("Playlist");
		return;
	}
	m_layout_singer->drawScore(window, LayoutSinger::PositionMode::TOP);
}
