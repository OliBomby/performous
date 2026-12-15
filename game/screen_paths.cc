#include "screen_paths.hh"
#include "log.hh"
#include "assets.hh"

#include "configuration.hh"
#include "controllers.hh"
#include "opengl_text.hh"
#include "audio.hh"
#include "i18n.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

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
	Window& window;
	notegraph::AudioDevicesTheme& theme;

	explicit Host(ScreenPaths& s): screen(s), window(s.getGame().getWindow()), theme(*s.m_theme) {}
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
	void background(float height) override {
		theme.bg->draw(window);
		auto& area = theme.back_h->dimensions;
		area.fixed_height(height);
		area.stretch(0.0f, area.height);
	}
	void highlight(float x, float y) override {
		theme.back_h->dimensions.left_at(x).center(y);
		theme.back_h->draw(window);
	}
	void title(menus::Row const& row, rust::Str name, float x, float alpha) override {
		ColorTrans c(window, Color::alpha(alpha));
		theme.device.dimensions.left_at(x).center(row.y);
		theme.device.draw(TextRenderer{}, window, std::string(name));
	}
	void comment(rust::Str text) override {
		theme.comment_bg->dimensions.center(0.0f).screen_bottom(-0.01f);
		theme.comment_bg->draw(window);
		theme.comment.dimensions.left_at(-0.48f).screen_bottom(-0.028f);
		theme.comment.draw(TextRenderer{}, window, std::string(text));
	}
};

void ScreenPaths::enter() {
	m_theme = std::make_unique<notegraph::AudioDevicesTheme>(notegraph::audio_devices_theme(TextRenderer{}));
	Host host(*this);
	try {
		m_picker->open(host, folderLocation(PathCache::getHomeDir()), {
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
	m_theme.reset();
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
	Host host(*this);
	try { m_picker->paint(host); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
