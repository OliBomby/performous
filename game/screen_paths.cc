#include "screen_paths.hh"

#include "configuration.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "audio.hh"
#include "i18n.hh"
#include "game.hh"

ScreenPaths::ScreenPaths(Game& game, devices::Session& audio, Songs& songs)
: Screen(game), m_audio(audio), m_songs(songs) {
}

void ScreenPaths::enter() {
	MenuSettings host(getGame(), m_audio);
	try {
		m_picker->open(TextRenderer{}, host, {
			{_("Hide hidden folders"), _("Hide hidden folders")},
			{_("Show hidden folders"), _("Show hidden folders")},
			{_("Add this folder"), _("Add current folder to song folders")},
			{_("Remove this folder"), _("Remove current folder from song folders")},
			{_(".."), _("Go to parent folder")},
			_("Open folder")
		});
	} catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPaths::exit() {
	m_picker->close();
	m_songs.reload();
}

void ScreenPaths::screenInput(desktop::ScreenInput const& event) {
	MenuSettings settings(getGame(), m_audio);
	try { menus::paths_key(settings, event); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPaths::manageEvent(input::Action const& ev) {
	MenuSettings host(getGame(), m_audio);
	try { m_picker->control(host, ev.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPaths::draw() {
	try { m_picker->paint(TextRenderer{}, getGame().getWindow()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
