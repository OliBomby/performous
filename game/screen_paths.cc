#include "screen_paths.hh"
#include "log.hh"
#include "assets.hh"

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

void ScreenPaths::screenInput(desktop::ScreenInput const& event) {
	menuSettingsKey(getGame(), menus::Style::Paths, event);
}

void ScreenPaths::manageEvent(input::Action const& ev) {
	switch (m_menu.navigate(menus::Style::Paths, ev.button, m_labels.size())) {
		case menus::Action::Pause: m_audio.togglePause(); break;
		case menus::Action::ReturnHome: getGame().activateScreen("Intro"); break;
		case menus::Action::Decrease:
		case menus::Action::Activate:
			if (m_labels.empty()) return;
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", std::string(m_labels.at(m_menu.selected).name));
			chooseFolder(m_menu.selected);
			break;
		case menus::Action::Idle: break;
	}
}

namespace {
	using Action = library::FolderAction;

	fs::path target(library::FolderRow const& row) {
		return fs::u8path(std::string(reinterpret_cast<char const*>(row.path.data()), row.path.size()));
	}

	menus::Caption folderOption(library::FolderRow const& row) {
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
	m_directory.choose(index, assets::bytes(path.string()), config["paths/songs"].listControl(),
		config["paths/showhiddenfolders"].b());
	generateMenuFromPath(std::move(path));
}

void ScreenPaths::generateMenuFromPath(fs::path path) {
	m_menu.reset();
	m_labels.clear();
	bool configured = config["paths/songs"].listControl().contains(assets::bytes(path.string()));
	auto root = path.u8string();
	auto parent = path.parent_path().u8string();
	m_directory = library::directory({reinterpret_cast<std::uint8_t const*>(root.data()), root.size()},
		{reinterpret_cast<std::uint8_t const*>(parent.data()), parent.size()}, config["paths/showhiddenfolders"].b(), configured);
	if (!m_directory.warning.empty())
		SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot list folders in {}: {}", path, std::string(m_directory.warning));
	try {
		m_labels.reserve(m_directory.rows.size());
		for (auto const& row: m_directory.rows) m_labels.push_back(folderOption(row));
	} catch (std::exception const& e) {
		SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot display folders in {}: {}", path, e.what());
	}
}

void ScreenPaths::draw() {
	auto& window = getGame().getWindow();

	m_theme->bg.draw(window);

	//draw menu:
	{
		m_theme->back_h.dimensions.fixed_height(0.065f);
		m_theme->back_h.dimensions.stretch(m_menuDimensions.width, m_theme->back_h.dimensions.height);
		auto list = m_menu.layout(menus::Style::Paths, m_labels.size(), false, 0.0, 0.0);
		for (std::size_t i = 0; i < list.count; ++i) {
			auto const& row = list.rows[i];
			auto const& opt = m_labels.at(row.index);
			if (row.selected) {
				m_theme->back_h.dimensions.left_at(list.x - list.margin).center(list.highlight);
				m_theme->back_h.draw(window);
			}
			ColorTrans c(window, Color::alpha(row.selected ? 1.0f : 0.8f));
			m_theme->device.dimensions.left_at(list.x).center(row.y);
			m_theme->device.draw(window, std::string(opt.name));
		}
	} //draw menu
	m_theme->comment_bg.dimensions.center(0.0f).screen_bottom(-0.01f);
	m_theme->comment_bg.draw(window);
	m_theme->comment.dimensions.left_at(-0.48f).screen_bottom(-0.028f);
	m_theme->comment.draw(window, std::string(m_labels.at(m_menu.selected).comment));

}
