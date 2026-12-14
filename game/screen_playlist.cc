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
	if (m_viewer->enter(config["game/playlist_screen_timeout"].ui(), config["game/autoplay"].b(),
			getGame().getCurrentPlayList().isEmpty())) {
		getGame().activateScreen("Songs");
	}
	getGame().loading(_("Loading song timestamps..."), 0.2f);
	createSongListMenu();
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
	m_options.clear();
	m_viewer->clear();
	m_menuTheme.reset();
	theme.reset();
	m_audio.togglePause();
	m_background.reset();
	m_cam.reset();
}


void ScreenPlaylist::manageEvent(input::NavEvent const& event) {
	using playlist::Effect;
	auto& game = getGame();
	auto& queue = game.getCurrentPlayList();
	auto command = m_viewer->navigate(event.button, event.menu, queue.size());
	switch (command.effect) {
		case Effect::Idle: break;
		case Effect::Pause: m_audio.togglePause(); break;
		case Effect::Show: showOptions(); break;
		case Effect::PlayNext: playNext(); break;
		case Effect::Play:
			if (auto next = queue.getSong(command.index)) {
				dynamic_cast<ScreenSing&>(*game.getScreen("Sing")).setSong(next);
				game.activateScreen("Sing");
			}
			break;
		case Effect::Shuffle: queue.shuffle(); createSongListMenu(); break;
		case Effect::Swap: queue.swap(command.index, command.other); createSongListMenu(); break;
		case Effect::Remove:
			queue.removeSong(command.index);
			if (queue.isEmpty()) game.activateScreen("Songs");
			else createSongListMenu();
			break;
		case Effect::Clear: queue.clear(); [[fallthrough]];
		case Effect::Browse: game.activateScreen("Songs"); break;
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
	if (m_viewer->expired() && !playNext()) return;
	if (m_cam && config["graphic/webcam"].b()) m_cam->render();
	draw_menu_options();
	//menu on top of everything
	if (!m_viewer->choices().empty()) {
		auto selected = m_viewer->selected();
		drawMenuOverlay(window, *m_menuTheme, m_menuDimensions, m_options.size(), selected,
			std::string(m_options.at(selected).comment), [&](std::size_t i) { return std::string(m_options[i].name); });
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

void ScreenPlaylist::showOptions() {
	using playlist::Choice;
	m_options.clear();
	for (auto choice: m_viewer->choices()) {
		switch (choice) {
			case Choice::Continue: m_options.push_back({_("Continue"), _("Continue playing")}); break;
			case Choice::Add: m_options.push_back({_("Add songs"), _("Open the song browser to add more songs")}); break;
			case Choice::Shuffle: m_options.push_back({_("Shuffle"), _("Randomize the order of the playlist")}); break;
			case Choice::Clear: m_options.push_back({_("Clear and exit"), _("Remove all the songs from the list")}); break;
			case Choice::Start: m_options.push_back({_("Continue"), _("Start the song already!")}); break;
			case Choice::PlayFirst: m_options.push_back({_("Play first"), _("Ignore the playlist's order and play this song first")}); break;
			case Choice::Remove: m_options.push_back({_("Remove"), _("Remove this song from the list")}); break;
			case Choice::MoveUp: m_options.push_back({_("Move up"), _("Move this song up the list")}); break;
			case Choice::MoveDown: m_options.push_back({_("Move down"), _("Move this song down the list")}); break;
			case Choice::Back: m_options.push_back({_("Back"), _("Back to playlist viewer")}); break;
		}
	}
}

void ScreenPlaylist::draw_menu_options() {
	auto& window = getGame().getWindow();
	auto titles = m_viewer->titles();
	auto layout = m_viewer->layout();
	for (std::size_t i = 0; i < layout.count; ++i) {
		auto const& row = layout.rows[i];
		auto title = std::string(titles.at(row.index));
		auto& text = row.selected ? theme->option_selected : getTextObject(title);
		text.dimensions.left(layout.x).center(row.y);
		text.draw(window, title);
	}
}

SvgTxtTheme& ScreenPlaylist::getTextObject(std::string const& txt) {
	if (theme->options.find(txt) != theme->options.end()) return (*theme->options.at(txt).get());
	std::pair<std::string, std::unique_ptr<SvgTxtTheme>> kv = std::make_pair(txt, std::make_unique<SvgTxtTheme>(findFile("mainmenu_option.svg"), config["graphic/text_lod"].f()));
	theme->options.insert(std::move(kv));
	return (*theme->options.at(txt).get());
}

void ScreenPlaylist::createSongListMenu() {
	auto currentList = getGame().getCurrentPlayList().snapshot();
	playlist::Schedule schedule{};
	auto timeout = config["game/playlist_screen_timeout"].ui();
	rust::Vec<rust::String> titles;
	titles.reserve(currentList->size() + 1);
	unsigned count = 1;
	for (auto const& song: *currentList) {
		auto songinfo = schedule.caption(count++, song->artist, song->title, song->getDurationSeconds(), timeout);
		titles.push_back(_(songinfo.c_str()));
	}
	titles.push_back(_("View more options"));
	m_viewer->rebuild(std::move(titles));
}
