#include "screen_intro.hh"

#include "fs.hh"
#include "graphic/glmath.hh"
#include "audio.hh"
#include "i18n.hh"
#include "controllers.hh"
#include "theme.hh"
#include "log.hh"
#include "game.hh"
#include "graphic/color_trans.hh"

#include <SDL_timer.h>

ScreenIntro::ScreenIntro(Game &game, std::string const& name, Audio& audio): Screen(game, name), m_audio(audio) {
}

void ScreenIntro::enter() {
	getGame().showLogo();

	m_audio.playMusic(getGame(), findFile("menu.ogg"), true);
	bool warn = m_intro->start(m_audio.hasPlayback());
	populateMenu();
	if (warn) getGame().dialog(std::string(_("No playback devices could be used.\n")) + _("\nPlease configure some before playing."));
	reloadGL();
	webserversetting = config["game/webserver_access"].ui();
	m_audio.playSample("notice.ogg");
}

void ScreenIntro::reloadGL() {
	theme = std::make_unique<ThemeIntro>();
}

void ScreenIntro::exit() {
	m_images = {};
	m_values.clear();
	theme.reset();
}

menus::IntroItem const& ScreenIntro::current() const {
	return m_intro->items().at(m_intro->selected());
}

ConfigItem* ScreenIntro::setting(menus::IntroItem const& item) const {
	return item.kind == menus::ItemKind::Setting ? m_values.at(item.binding) : nullptr;
}

std::string ScreenIntro::title(menus::IntroItem const& item) const {
	auto* value = setting(item);
	if (!value) return std::string(item.caption.name);
	return value->getShortDesc().empty() ? value->getValue() : value->getShortDesc();
}

void ScreenIntro::manageEvent(input::NavEvent const& event) {
	using menus::IntroAction;
	auto cmd = m_intro->handle(event.button);
	switch (cmd.action) {
		case IntroAction::Idle: break;
		case IntroAction::Pause: m_audio.togglePause(); break;
		case IntroAction::Enter:
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", std::string(cmd.name));
			break;
		case IntroAction::Change:
			SpdLogger::debug(LogSystem::LOGGER, "Trying to change value for menu option={}", title(current()));
			changeMenuValue(getGame(), *m_values.at(cmd.binding), cmd.direction);
			break;
		case IntroAction::Activate:
		case IntroAction::Quit:
			SpdLogger::debug(LogSystem::LOGGER, "Entering screen={}...", std::string(cmd.name));
			if (cmd.action == IntroAction::Quit) getGame().finished();
			else getGame().activateScreen(std::string(cmd.name));
			break;
	}
}

void ScreenIntro::manageEvent(SDL_Event event) {
	menuSettingsKey(getGame(), menus::Style::Intro, event, m_intro->level(), setting(current()));
}

void ScreenIntro::draw_menu_options() {
	auto& window = getGame().getWindow();
	auto opts = m_intro->items();
	auto list = m_intro->list();
	float wcounter = 0.0f;
	theme->back_h.dimensions.fixedHeight(0.038f);
	theme->back_h.dimensions.stretch(m_width, theme->back_h.dimensions.h());
	for (std::size_t i = 0; i < list.count; ++i) {
		auto const& row = list.rows[i];
		auto const& opt = opts.at(row.index);
		auto* value = setting(opt);
		bool active = opt.enabled && (!value || value->getType() != "option_list" || value->ol().size() > 1);
		ColorTrans fade(window, Color::alpha(list.alpha));
		if (row.selected) {
			theme->back_h.dimensions.left(list.x - list.margin).center(list.highlight);
			theme->back_h.draw(window);
			// Draw the text, dim if option not available
			{
				ColorTrans c(window, Color::alpha(active ? 1.0f : 0.5f));
				theme->option_selected.dimensions.left(list.x).center(row.y);
				theme->option_selected.draw(window, _(title(opt)));
			}
			wcounter = std::max(wcounter, theme->option_selected.w() + 2.0f * list.margin); // Calculate the widest entry
			// If this is a config item, show the value below
			if (value) {
				theme->option_selected.dimensions.left(list.x + list.margin).center(list.value_y);
				theme->option_selected.draw(window, "<  " + _(value->getValue()) + "  >");
			}

		// Regular option (not selected)
		} else {
			std::string label = _(title(opt));
			SvgTxtTheme& txt = getTextObject(label);
			ColorTrans c(window, Color::alpha(active ? 1.0f : 0.5f));
			txt.dimensions.left(list.x).center(row.y);
			txt.draw(window, label);
			wcounter = std::max(wcounter, txt.w() + 2.0f * list.margin); // Calculate the widest entry
		}
	}
	m_width = wcounter;
}

void ScreenIntro::draw() {
	auto& window = getGame().getWindow();
	glutil::GLErrorChecker glerror("ScreenIntro::draw()");
	{
		ColorTrans c(window, glmath::rotate(menus::rotation(SDL_GetTicks()), glmath::vec3(1.0f, 1.0f, 1.0f)));
		theme->bg.draw(window);
	}
	auto const& item = current();
	auto* value = setting(item);
	if (!value) m_images.at(item.image)->draw(window);
	// Comment
	theme->comment_bg.dimensions.center().screenBottom(-0.01f);
	theme->comment_bg.draw(window);
	theme->comment.dimensions.left(-0.48f).screenBottom(-0.028f);
	theme->comment.draw(window, _(value ? value->getLongDesc() : std::string(item.caption.comment)));
	// Key help for config
	if (m_intro->level() > 0) {
		theme->short_comment_bg.dimensions.stretch(theme->short_comment.w() + 0.065f, 0.025f);
		theme->short_comment_bg.dimensions.left(-0.54f).screenBottom(-0.054f);
		theme->short_comment_bg.draw(window);
		theme->short_comment.dimensions.left(-0.48f).screenBottom(-0.067f);
		theme->short_comment.draw(window, _("Ctrl + S to save, Ctrl + R to reset defaults"));
	}
	// Menu
	draw_menu_options();
	draw_webserverNotice();
}

SvgTxtTheme& ScreenIntro::getTextObject(std::string const& txt) {
	if (theme->options.find(txt) != theme->options.end()) return (*theme->options.at(txt).get());
	std::pair<std::string, std::unique_ptr<SvgTxtTheme>> kv = std::make_pair(txt, std::make_unique<SvgTxtTheme>(findFile("mainmenu_option.svg"), config["graphic/text_lod"].f()));
	theme->options.insert(std::move(kv));
	return (*theme->options.at(txt).get());
}

void ScreenIntro::populateMenu() {
	m_images = {
		std::make_unique<Texture>(findFile("intro_sing.svg")),
		std::make_unique<Texture>(findFile("intro_practice.svg")),
		std::make_unique<Texture>(findFile("intro_configure.svg")),
		std::make_unique<Texture>(findFile("intro_quit.svg"))
	};
	auto keys = m_intro->configure({{
		{translate_noop("Perform"), translate_noop("Start performing!")},
		{translate_noop("Practice"), translate_noop("Check your skills or test the microphones.")},
		{translate_noop("Configure"), translate_noop("Configure audio and game options.")},
		{translate_noop("Quit"), translate_noop("Leave the game.")}
	}}, {configMenu.data(), configMenu.size()});
	m_values.clear();
	m_values.reserve(keys.size());
	for (auto const& key: keys) m_values.push_back(&config[std::string(key)]);
}

#ifdef USE_WEBSERVER

void ScreenIntro::draw_webserverNotice() {
	auto& window = getGame().getWindow();
	if (m_intro->notice(webserversetting)) {
		std::stringstream m_webserverStatusString;
		std::string message = getGame().subscribeWebserverMessages();
		m_webserverStatusString << _("Webserver active!\n connect to this computer\nusing: ") << message;
		theme->WebserverNotice.draw(window, m_webserverStatusString.str());
	}
}

#else
void ScreenIntro::draw_webserverNotice() {}
#endif
