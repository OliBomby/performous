#include "screen_players.hh"
#include "song.hh"

#include "game.hh"
#include "configuration.hh"
#include "audio.hh"
#include "database.hh"
#include "util.hh"
#include "opengl_text.hh"
#include "i18n.hh"
#include "controllers.hh"

ScreenPlayers::ScreenPlayers(Game& game, devices::Session& audio, Database& database):
  Screen(game), m_audio(audio), m_database(database) {}

void ScreenPlayers::enter() {
	m_art = profiles::player_art(TextRenderer{}, m_song->vocals, config["game/notegraphscalingmode"].ui());
	m_audio.fade_music(*config.live);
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
	m_art.reset();
	m_database.save();
}

struct ScreenPlayers::Host final: profiles::EntryHost {
	ScreenPlayers& screen;
	explicit Host(ScreenPlayers& s): screen(s) {}
	profiles::Profiles& players() override { return screen.m_database.m_book->players(); }
	void activate(rust::Str name) override { screen.getGame().activateScreen(std::string(name)); }
	void pause() override { screen.m_audio.toggle_pause(); }
	bool submit(profiles::ScoreEntry& entry) override { return screen.m_database.submit(screen.m_song, entry); }
};

void ScreenPlayers::manageEvent(input::Action const& event) {
	Host host(*this);
	try { m_entry->dispatch(host, profiles::resources(), event.button, !m_database.scores->rows().empty()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPlayers::screenInput(desktop::ScreenInput const& event) {
	m_entry->type_name(m_database.m_book->players(), profiles::resources(), event.text, event.backspace);
}

void ScreenPlayers::draw() {
	try {
		if ((*m_art)->draw(TextRenderer{}, getGame().getWindow(), *m_entry, *m_database.cur,
				{m_database.m_book->players(), *m_database.scores, profiles::resources(), m_song->vocals}))
			getGame().activateScreen("Playlist");
	} catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
