#include "screen_paths.hh"
#include "performous-core/src/library.rs.h"
#include "log.hh"
#include <algorithm>

#include "configuration.hh"
#include "controllers.hh"
#include "platform.hh"
#include "theme.hh"
#include "audio.hh"
#include "i18n.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

ScreenPaths::ScreenPaths(Game &game, std::string const& name, Audio& audio, Songs& songs)
: Screen(game, name), m_audio(audio), m_songs(songs) {
}

void ScreenPaths::enter() {
	m_theme = std::make_unique<ThemeAudioDevices>();
	generateMenuFromPath(PathCache::getHomeDir());
}

void ScreenPaths::exit() {
	m_theme.reset();
	m_songs.reload();
}

void ScreenPaths::manageEvent(SDL_Event event) {
	if (event.type == SDL_KEYDOWN) {
		SDL_Keycode key = event.key.keysym.scancode;
		std::uint16_t modifier = event.key.keysym.mod;
		// Reset to defaults
		if (key == SDL_SCANCODE_R && modifier & Platform::shortcutModifier()) {
			config["paths/songs"].reset(modifier & KMOD_ALT);
			config["paths/system"].reset(modifier & KMOD_ALT);
			// TODO: Save
		}
		else if (key == SDL_SCANCODE_S && modifier & Platform::shortcutModifier()) {
			writeConfig(getGame(), modifier & KMOD_ALT);
			getGame().flashMessage((modifier & KMOD_ALT)
				? _("Settings saved as system defaults.") : _("Settings saved."));
		}
	}
}

void ScreenPaths::manageEvent(input::NavEvent const& ev) {
	if (ev.button == input::NavButton::CANCEL) {
		getGame().activateScreen("Intro");
	}
	else if (ev.button == input::NavButton::PAUSE) m_audio.togglePause();
	else if (ev.button == input::NavButton::DOWN) m_menu.move(1); //one down
	else if (ev.button == input::NavButton::MOREDOWN) m_menu.move(5); //five down (page-dwon-key)
	else if (ev.button == input::NavButton::UP) m_menu.move(-1); //one up
	else if (ev.button == input::NavButton::MOREUP) m_menu.move(-5); //five up (page up key)
	else if (ev.button == input::NavButton::START) m_menu.action(getGame()); //enter: execute currently selected option.
}

void ScreenPaths::generateMenuFromPath(fs::path path) {
	m_menu.clear();
	auto const& folders = config["paths/songs"].sl();
	auto const name = path.string();
	bool const configured = std::find(folders.begin(), folders.end(), name) != folders.end();
	bool const hidden = config["paths/showhiddenfolders"].b();
	auto const visibility = hidden ? _("Hide hidden folders") : _("Show hidden folders");
	m_menu.add(MenuOption(visibility, visibility)).call([this, path, hidden]() {
		config["paths/showhiddenfolders"].b() = !hidden;
		generateMenuFromPath(path);
	});

	auto label = configured ? _("Remove this folder") : _("Add this folder");
	auto comment = configured ? _("Remove current folder from song folders") : _("Add current folder to song folders");
	m_menu.add(MenuOption(label, comment)).call([this, path, configured]() {
		// Ctrl+R can replace the vector while the menu stays open.
		auto& list = config["paths/songs"].sl();
		auto it = std::find(list.begin(), list.end(), path.string());
		if (configured) {
			if (it != list.end()) list.erase(it);
		} else if (it == list.end()) {
			list.push_back(path.string());
		}
		generateMenuFromPath(path);
	});
	auto parent = path.parent_path();
	if (!parent.empty() && parent != path) {
		m_menu.add(MenuOption(_(".."), _("Go to parent folder"))).call([this, parent]() {
			generateMenuFromPath(parent);
		});
	}

	try {
		auto root = path.u8string();
		auto entries = library::folders({reinterpret_cast<std::uint8_t const*>(root.data()), root.size()}, hidden);
		for (auto const& entry: entries) {
			auto filename = std::string(reinterpret_cast<char const*>(entry.name.data()), entry.name.size());
			auto child = path / fs::u8path(filename);
			m_menu.add(MenuOption(child.string(), _("Open folder"))).call([this, child]() {
				generateMenuFromPath(child);
			});
		}
	} catch (std::exception const& e) {
		// The folder may disappear between listing it and opening it.
		SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot list folders in {}: {}", path, e.what());
	}
}


void ScreenPaths::draw() {
	auto& window = getGame().getWindow();

	m_theme->bg.draw(window);

	//draw menu:
	{
		m_theme->back_h.dimensions.fixedHeight(0.065f);
		m_theme->back_h.dimensions.stretch(m_menu.dimensions.w(), m_theme->back_h.dimensions.h());
		auto const& opts = m_menu.getOptions();
		auto list = m_menu.layout(menus::Style::Paths, 0.0, m_selAnim.get());
		for (std::size_t i = 0; i < list.count; ++i) {
			auto const& row = list.rows[i];
			auto const& opt = opts.at(row.index);
			if (row.selected) {
				m_theme->back_h.dimensions.left(list.x - list.margin).center(list.highlight);
				m_theme->back_h.draw(window);
			}
			ColorTrans c(window, Color::alpha(opt.isActive() ? (row.selected ? 1.0f : 0.8f) : 0.5f));
			m_theme->device.dimensions.left(list.x).center(row.y);
			m_theme->device.draw(window, opt.getName());
		}
	} //draw menu
	m_theme->comment_bg.dimensions.center().screenBottom(-0.01f);
	m_theme->comment_bg.draw(window);
	m_theme->comment.dimensions.left(-0.48f).screenBottom(-0.028f);
	m_theme->comment.draw(window, m_menu.current().getComment());

}
