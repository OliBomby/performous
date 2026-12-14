#include "screen_paths.hh"
#include "log.hh"
#include <algorithm>

#include "configuration.hh"
#include "controllers.hh"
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
	m_menu.settingsKey(getGame(), menus::Style::Paths, event);
}

void ScreenPaths::manageEvent(input::NavEvent const& ev) {
	m_menu.navigate(getGame(), m_audio, menus::Style::Paths, ev.button);
}

namespace {
	using Action = library::FolderAction;

	fs::path target(library::FolderRow const& row) {
		return fs::u8path(std::string(reinterpret_cast<char const*>(row.path.data()), row.path.size()));
	}

	MenuOption folderOption(library::FolderRow const& row) {
		switch (row.action) {
			case Action::Hide: return {_("Hide hidden folders"), _("Hide hidden folders")};
			case Action::Show: return {_("Show hidden folders"), _("Show hidden folders")};
			case Action::Add: return {_("Add this folder"), _("Add current folder to song folders")};
			case Action::Remove: return {_("Remove this folder"), _("Remove current folder from song folders")};
			case Action::Parent: return {_(".."), _("Go to parent folder")};
			case Action::Child: return {target(row).string(), _("Open folder")};
			case Action::Refresh: break;
		}
		throw std::logic_error("Unknown folder option");
	}
}

void ScreenPaths::chooseFolder(std::size_t index) {
	auto path = target(m_directory.rows.at(index));
	auto& folders = config["paths/songs"].sl();
	auto it = std::find(folders.begin(), folders.end(), path.string());
	switch (m_directory.activation(index, it != folders.end())) {
		case Action::Show: config["paths/showhiddenfolders"].b() = true; break;
		case Action::Hide: config["paths/showhiddenfolders"].b() = false; break;
		case Action::Add: folders.push_back(path.string()); break;
		case Action::Remove: folders.erase(it); break;
		default: break;
	}
	generateMenuFromPath(std::move(path));
}

void ScreenPaths::generateMenuFromPath(fs::path path) {
	m_menu.clear();
	auto const& folders = config["paths/songs"].sl();
	bool configured = std::find(folders.begin(), folders.end(), path.string()) != folders.end();
	auto root = path.u8string();
	auto parent = path.parent_path().u8string();
	m_directory = library::directory({reinterpret_cast<std::uint8_t const*>(root.data()), root.size()},
		{reinterpret_cast<std::uint8_t const*>(parent.data()), parent.size()}, config["paths/showhiddenfolders"].b(), configured);
	if (!m_directory.warning.empty())
		SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot list folders in {}: {}", path, std::string(m_directory.warning));
	try {
		std::size_t index = 0;
		for (auto const& row: m_directory.rows) {
			m_menu.add(folderOption(row)).call([this, index] { chooseFolder(index); });
			++index;
		}
	} catch (std::exception const& e) {
		SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot display folders in {}: {}", path, e.what());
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
		auto list = m_menu.layout(menus::Style::Paths, 0.0, 0.0);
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
