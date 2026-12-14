#include "screen_playlist.hh"
#include "menu.hh"
#include "screen_sing.hh"
#include "playlist.hh"
#include "theme.hh"
#include "util.hh"
#include "i18n.hh"

ScreenPlaylist::ScreenPlaylist(Game &game, std::string const& name,Audio& audio, Songs& songs, Backgrounds& bgs):
	Screen(game, name), m_audio(audio), m_songs(songs), m_backgrounds(bgs)
{}

void ScreenPlaylist::enter() {
	// Initialize webcam
	getGame().loading(_("Initializing webcam..."), 0.1f);
	if (config["graphic/webcam"].b() && Webcam::enabled()) {
		try {
			m_cam = std::make_unique<Webcam>(getGame().getWindow(), config["graphic/webcamid"].ui());
		} catch (std::exception& e) {
			SpdLogger::error(LogSystem::WEBCAM, "Exception={}", e.what());
		}
	}
	m_audio.togglePause();
	if (getGame().getCurrentPlayList().isEmpty()) {
		if(!config["game/autoplay"].b()) {
			getGame().activateScreen("Songs");
		}
	}
	m_viewer = {};
	m_nextTimer.setValue(config["game/playlist_screen_timeout"].ui());
	overlay_menu.close();
	getGame().loading(_("Loading song timestamps..."), 0.2f);
	createSongListMenu();
	songlist_menu.open();
	reloadGL();
}

void ScreenPlaylist::prepare() {
	return;
}

void ScreenPlaylist::reloadGL() {
	theme = std::make_unique<ThemePlaylistScreen>();
	m_menuTheme = std::make_unique<ThemeInstrumentMenu>();
	m_covers.reload();
}

void ScreenPlaylist::exit() {
	overlay_menu.clear();
	songlist_menu.clear();
	m_menuTheme.reset();
	theme.reset();
	m_audio.togglePause();
	m_background.reset();
	m_cam.reset();
}


void ScreenPlaylist::manageEvent(input::NavEvent const& event) {
	using playlist::Action;
	Menu& menu = overlay_menu.isOpen() ? overlay_menu : songlist_menu;
	switch (m_viewer.handle(event.button, event.menu, overlay_menu.isOpen())) {
		case Action::Close: overlay_menu.close(); break;
		case Action::Options: createEscMenu(); overlay_menu.open(); break;
		case Action::Pause: m_audio.togglePause(); break;
		case Action::Activate: menu.action(getGame()); break;
		case Action::Previous: menu.move(-1); break;
		case Action::Next: menu.move(1); break;
		case Action::Idle: break;
	}
}

void ScreenPlaylist::manageEvent(SDL_Event) {
	return;
}

bool ScreenPlaylist::playNext() {
	auto* screen = dynamic_cast<ScreenSing*>(getGame().getScreen("Sing"));
	if (!screen) return false;
	auto next = getGame().getCurrentPlayList().getNext();
	if (!next) {
		m_songs.setFilter("");
		if (m_songs.empty()) {
			getGame().activateScreen("Songs");
			return false;
		}
		next = m_songs[static_cast<std::size_t>(std::rand()) % m_songs.size()];
	}
	screen->setSong(next);
	getGame().activateScreen("Sing");
	return true;
}

void ScreenPlaylist::draw() {
	auto& window = getGame().getWindow();
	if (!m_background || m_background->empty()) {
		auto path = m_backgrounds.getRandom();
		if (!path.empty()) m_background = std::make_unique<Texture>(path);
	}
	if (m_background) m_background->draw(window);
	if (m_viewer.timed_out(m_nextTimer.get()) && !playNext()) return;
	if (m_cam && config["graphic/webcam"].b()) m_cam->render();
	draw_menu_options();
	//menu on top of everything
	if (overlay_menu.isOpen()) {
		overlay_menu.drawOverlay(getGame().getWindow(), *m_menuTheme);
	}
	if (getGame().getCurrentPlayList().takeRemoteEdit()) createSongListMenu();
	auto snapshot = getGame().getCurrentPlayList().snapshot();
	auto covers = playlist::covers(snapshot->size());
	for (std::size_t i = covers.count; i > 0; --i) {
		Texture& s = m_covers.get(*snapshot->at(i - 1));
		using namespace glmath;
		Transform trans(window,
		  translate(vec3(covers.x[i - 1], 0.045f, 0.0f))
		  * rotate(-0.0, vec3(0.0f, 1.0f, 0.0f))
		);
		s.dimensions.middle().screenBottom(-0.06f).fitInside(0.08f, 0.08f);
		s.draw(window);
	}
}

void ScreenPlaylist::createEscMenu() {
	overlay_menu.clear();
	overlay_menu.add(MenuOption(_("Continue"), _("Continue playing"))).call([this]() {
		playNext();
	});
	overlay_menu.add(MenuOption(_("Add songs"), _("Open the song browser to add more songs"))).screen("Songs");
	overlay_menu.add(MenuOption(_("Shuffle"), _("Randomize the order of the playlist"))).call([this]() {
		getGame().getCurrentPlayList().shuffle();
		overlay_menu.close();
		createSongListMenu();
	});
	overlay_menu.add(MenuOption(_("Clear and exit"), _("Remove all the songs from the list"))).call([this]() {
		getGame().getCurrentPlayList().clear();
		overlay_menu.close();
		getGame().activateScreen("Songs");
	});
	overlay_menu.add(MenuOption(_("Back"), _("Back to playlist viewer"))).call([this]() {
		overlay_menu.close();
	});
}

void ScreenPlaylist::draw_menu_options() {
	auto& window = getGame().getWindow();
	auto const& opts = songlist_menu.getOptions();
	auto depth = m_submenuAnim.get();
	auto list = songlist_menu.layout(menus::Style::Playlist, depth, m_selAnim.get());
	float wcounter = 0.0f;
	for (std::size_t i = 0; i < list.count; ++i) {
		auto const& row = list.rows[i];
		auto const& opt = opts.at(row.index);
		ColorTrans fade(window, Color::alpha(list.alpha));
		if (row.selected) {
			// Draw the text, dim if option not available
			{
				ColorTrans c(window, Color::alpha(opt.isActive() ? 1.0f : 0.5f));
				theme->option_selected.dimensions.left(list.x).center(row.y);
				theme->option_selected.draw(window, opt.getName());
			}
			wcounter = std::max(wcounter, theme->option_selected.w() + 2.0f * list.margin); // Calculate the widest entry
			// If this is a config item, show the value below
			if (opt.type == MenuOption::Type::CHANGE_VALUE) {
				theme->option_selected.dimensions.left(list.x + list.margin).center(list.value_y);
				theme->option_selected.draw(window, "<  " + opt.value->getValue() + "  >");
			}

		// Regular option (not selected)
		} else {
			std::string title = opt.getName();
			SvgTxtTheme& txt = getTextObject(title);
			ColorTrans c(window, Color::alpha(opt.isActive() ? 1.0f : 0.5f));
			txt.dimensions.left(list.x).center(row.y);
			txt.draw(window, title);
			wcounter = std::max(wcounter, txt.w() + 2.0f * list.margin); // Calculate the widest entry
		}
	}
	songlist_menu.dimensions.stretch(wcounter, 1.0f);
}

SvgTxtTheme& ScreenPlaylist::getTextObject(std::string const& txt) {
	if (theme->options.find(txt) != theme->options.end()) return (*theme->options.at(txt).get());
	std::pair<std::string, std::unique_ptr<SvgTxtTheme>> kv = std::make_pair(txt, std::make_unique<SvgTxtTheme>(findFile("mainmenu_option.svg"), config["graphic/text_lod"].f()));
	theme->options.insert(std::move(kv));
	return (*theme->options.at(txt).get());
}

void ScreenPlaylist::createSongListMenu() {
	unsigned count = 1;
	songlist_menu.clear();
	auto currentList = getGame().getCurrentPlayList().snapshot();
	playlist::Schedule schedule{};
	auto timeout = config["game/playlist_screen_timeout"].ui();
	for (auto const& song: *currentList) {
		auto songinfo = schedule.caption(count, song->artist, song->title, song->getDurationSeconds(), timeout);
		songlist_menu.add(MenuOption(_(songinfo.c_str()),_("Press enter to view song options"))).call([this, count]() {
			createSongMenu(count);
			overlay_menu.open();
		});
		count++;
	}
	songlist_menu.add(MenuOption(_("View more options"),_("View general playlist settings"))).call([this]() {
		createEscMenu();
		overlay_menu.open();
	});
}

void ScreenPlaylist::createSongMenu(unsigned songNumber) {
	overlay_menu.clear();
	std::string firstOption = songNumber >= 2 ? _("Play first") : _("Continue");
	std::string firstDesc = songNumber >= 2 ?
		_("Ignore the playlist's order and play this song first") :
		_("Start the song already!");

	auto& game = getGame();

	overlay_menu.add(MenuOption(firstOption, firstDesc)).call([songNumber, &game]() {
		Screen* s = game.getScreen("Sing");
		ScreenSing* ss = dynamic_cast<ScreenSing*>(s);
		assert(ss);
		if (auto next = game.getCurrentPlayList().getSong(songNumber - 1u)) {
			ss->setSong(next);
			game.activateScreen("Sing");
		}
	});
	overlay_menu.add(MenuOption(_("Remove"), _("Remove this song from the list"))).call([this, songNumber]() {
		// Minus 1 so it doesn´t remove #2 when you´ve selected #1
		getGame().getCurrentPlayList().removeSong(songNumber - 1u);
		overlay_menu.close();
		if (getGame().getCurrentPlayList().isEmpty()) {
			getGame().activateScreen("Songs");
		} else {
			createSongListMenu();
		}
	});
	if (songNumber >= 2u) { //can't move up first song
		overlay_menu.add(MenuOption(_("Move up"), _("Move this song up the list"))).call([this, songNumber]() {
			getGame().getCurrentPlayList().swap(songNumber -1u, songNumber -2u);
			createSongListMenu();
			overlay_menu.close();
		});
	}
	unsigned size = static_cast<unsigned>(getGame().getCurrentPlayList().size());
	if (songNumber < size) { //can't move down the last song
		overlay_menu.add(MenuOption(_("Move down"), _("Move this song down the list"))).call([this, songNumber]() {
			getGame().getCurrentPlayList().swap(songNumber -1, songNumber);
			createSongListMenu();
			overlay_menu.close();
		});
	}
	overlay_menu.add(MenuOption(_("Back"), _("Back to playlist viewer"))).call([this]() {
		overlay_menu.close();
	});
}
