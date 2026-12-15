#include "screen_paths.hh"
#include "log.hh"
#include "assets.hh"

#include "configuration.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "audio.hh"
#include "i18n.hh"
#include "game.hh"

ScreenPaths::ScreenPaths(Game& game, devices::Session& audio, Songs& songs)
: Screen(game), m_audio(audio), m_songs(songs) {
}

namespace {
	rust::Vec<std::uint8_t> bytes(std::string const& text) {
		rust::Vec<std::uint8_t> result;
		result.reserve(text.size());
		for (auto ch: text) result.push_back(static_cast<std::uint8_t>(ch));
		return result;
	}

	menus::Location folderLocation(fs::path const& path) {
		// Preserve drive and UNC roots, trailing separators and the native
		// encoding used by paths/songs on Windows.
		return {bytes(path.u8string()), bytes(path.parent_path().u8string()), bytes(path.string())};
	}
}

struct ScreenPaths::Host final: menus::FolderHost {
	ScreenPaths& screen;
	explicit Host(ScreenPaths& s): screen(s) {}
	menus::Location location(Bytes path) const override { return folderLocation(assets::path(path)); }
	rust::String display_name(Bytes path) const override { return assets::path(path).string(); }
	void warning(Bytes path, rust::Str message, bool display) const override {
		if (display)
			SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot display folders in {}: {}", assets::path(path), std::string(message));
		else
			SpdLogger::warn(LogSystem::FILESYSTEM, "Cannot list folders in {}: {}", assets::path(path), std::string(message));
	}
	settings::Control& folders() override { return stringList(config["paths/songs"]); }
	bool hidden() const override { return config["paths/showhiddenfolders"].b(); }
	void show_hidden(bool enabled) override { config["paths/showhiddenfolders"].set_flag(enabled); }
	void pause() override { screen.m_audio.toggle_pause(); }
	void intro() override { screen.getGame().activateScreen("Intro"); }
	void selected(rust::Str name) const override {
		SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", std::string(name));
	}
};

void ScreenPaths::enter() {
	Host host(*this);
	try {
		m_picker->open(TextRenderer{}, host, folderLocation(PathCache::getHomeDir()), {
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
	Host host(*this);
	try { m_picker->control(host, ev.button); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void ScreenPaths::draw() {
	try { m_picker->paint(TextRenderer{}, getGame().getWindow()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
