#include "screen_players.hh"
#include "song.hh"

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
#include "notegraphscalerfactory.hh"

#include <fmt/format.h>

#include <cstring>

ScreenPlayers::ScreenPlayers(Game &game, std::string const& name, Audio& audio, Database& database):
  Screen(game, name), m_audio(audio), m_database(database), m_players(database.m_players)
{
	m_players.setAnimMargins(5.0, 5.0);
}

void ScreenPlayers::enter() {
	const auto scaler = NoteGraphScalerFactory(config).create(m_song->getVocalTrack(0u));
	m_layout_singer = std::make_unique<LayoutSinger>(m_song->getVocalTrack(0u), m_database, scaler);
	theme = std::make_unique<ThemeSongs>();
	m_emptyCover = std::make_unique<Texture>(findFile("no_player_image.svg"));
	m_players.setFilter("");
	m_audio.fadeout(getGame());
	m_entry->start(config["game/highscore_timeout"].ui());
	if (m_database.scores.empty() || !m_database.reachedHiscore(m_song)) {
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

void ScreenPlayers::manageEvent(input::NavEvent const& event) {
	using Action = profiles::Action;
	auto action = m_entry->navigate(event.button, m_players.isEmpty(), !m_database.scores.empty());
	switch (action) {
		case Action::Idle: break;
		case Action::Songs: getGame().activateScreen("Songs"); break;
		case Action::Filter: m_players.setFilter(""); break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::Previous: m_players.advance(-1); break;
		case Action::Next: m_players.advance(1); break;
		case Action::PageUp: m_players.advance(-10); break;
		case Action::PageDown: m_players.advance(10); break;
		case Action::Create: {
			auto name = std::string(m_entry->search());
			m_players.addPlayer(name);
			m_players.setFilter(name);
			m_players.update();
			[[fallthrough]];
		}
		case Action::Save:
			m_database.addHiscore(m_song);
			m_database.scores.pop_front();
			if (m_entry->next_score(!m_database.scores.empty() && m_database.reachedHiscore(m_song)))
				m_players.setFilter("");
			else getGame().activateScreen("Playlist");
			break;
	}
}

void ScreenPlayers::manageEvent(SDL_Event event) {
	auto text = event.type == SDL_TEXTINPUT ? event.text.text : "";
	bool backspace = event.type == SDL_KEYDOWN && event.key.keysym.scancode == SDL_SCANCODE_BACKSPACE;
	if (m_entry->edit({reinterpret_cast<std::uint8_t const*>(text), std::strlen(text)}, backspace))
		m_players.setFilter(std::string(m_entry->search()));
}

Texture& ScreenPlayers::cover(fs::path const& path) {
	if (path.empty()) return *m_emptyCover;
	auto it = m_covers.find(path);
	if (it == m_covers.end()) it = m_covers.emplace(path, std::make_unique<Texture>(path)).first;
	return *it->second;
}

void ScreenPlayers::draw() {
	auto& window = getGame().getWindow();
	m_players.update(); // Poll for new players
	theme->bg.draw(window);
	std::string song, order;
	using Prompt = profiles::Prompt;
	switch (m_entry->prompt(m_players.isEmpty(), !m_database.scores.empty())) {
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
			auto const& score = m_database.scores.front();
			song = fmt::format("{}\n{}", score.track, fmt::format(_("You reached {0} points!"), score.score));
			order = fmt::format("{}\n{} {}\n\n", _("Change player with arrow keys."), _("Name:"), m_players.current().name);
			if (m_entry->search().empty()) order += _("Type text to filter or create a new player.");
			else order += fmt::format("{} {}\n", _("Search Text:"), std::string(m_entry->search()));

			auto list = profiles::avatars(m_players.currentPosition(), m_players.count());
			for (std::size_t i = 0; i < list.count; ++i) {
				auto const& avatar = list.items[i];
				auto& image = cover(m_players[avatar.index].path);
				image.dimensions.middle(avatar.x).bottom(avatar.bottom).fitInside(avatar.size, avatar.size);
				image.draw(window);
				image.dimensions.top(avatar.top);
				image.tex = TexCoords(0, 1, 1, 0);
				ColorTrans reflection(window, Color::alpha(0.4f));
				image.draw(window);
				image.tex = TexCoords();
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
