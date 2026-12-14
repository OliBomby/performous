#include "menu.hh"

#include "audio.hh"
#include "platform.hh"
#include "fs.hh"
#include "game.hh"
#include "log.hh"
#include "screen.hh"
#include "texture.hh"
#include "theme.hh"

MenuOption::MenuOption(std::string const& nm, std::string const& comm, MenuImage img):
  type(), value(), newValue(), callback(), image(img), name(nm), comment(comm), namePtr(), commentPtr()
{}

std::string MenuOption::getName() const {
	if (namePtr) return *namePtr;
	if (!name.empty()) return name;
	if (value) return value->getValue();
	return "";
}

std::string MenuOption::getVirtName() const {
	return virtualName.empty() ? std::string() : virtualName;
}

const std::string& MenuOption::getComment() const { return commentPtr ? *commentPtr : comment; }

bool MenuOption::isActive() const {
	if (type == Type::OPEN_SUBMENU && options.empty()) return false;
	if (type == Type::CHANGE_VALUE) {
		if (!value) return false;
		if (value->getType() == "option_list" && value->ol().size() <= 1) return false;
	}
	return true;
}


Menu::Menu(): m_state(menus::state()) {}

MenuOption &Menu::add(MenuOption opt) {
	root_options.emplace_back(std::move(opt));
	clear(true); // Adding resets menu stack
	return root_options.back();
}

void Menu::move(int dir) {
	m_state.step(dir, getOptions().size());
}

void Menu::select(unsigned sel) {
	m_state.select(sel, getOptions().size());
}

menus::Layout Menu::layout(menus::Style style, double depth, double selection) const {
	auto const& items = getOptions();
	bool showValue = !items.empty() && items.at(curIndex()).type == MenuOption::Type::CHANGE_VALUE;
	return m_state.layout(style, items.size(), showValue, depth, selection);
}

void Menu::navigate(Game& game, Audio& audio, menus::Style style, input::NavButton button) {
	switch (m_state.navigate(style, button, getOptions().size())) {
		case menus::Action::Idle: break;
		case menus::Action::Pause: audio.togglePause(); break;
		case menus::Action::ReturnHome: game.activateScreen("Intro"); break;
		case menus::Action::Activate: action(game); break;
		case menus::Action::Decrease: action(game, -1); break;
	}
}

void Menu::settingsKey(Game& game, menus::Style style, SDL_Event const& event) {
	if (event.type != SDL_KEYDOWN) return;
	auto const& key = event.key.keysym;
	auto cmd = menus::settings_key(style, getSubmenuLevel(), key.scancode, key.mod, Platform::shortcutModifier());
	switch (cmd.action) {
		case menus::Shortcut::Ignore: break;
		case menus::Shortcut::Reset:
			if (style == menus::Style::Paths) {
				config["paths/songs"].reset(cmd.system);
				config["paths/system"].reset(cmd.system);
			} else if (!empty() && current().value) current().value->reset(cmd.system);
			break;
		case menus::Shortcut::Save:
			writeConfig(game, cmd.system);
			game.flashMessage(cmd.system ? _("Settings saved as system defaults.") : _("Settings saved."));
			break;
	}
}

void Menu::action(Game& game, int dir) {
	if (empty()) return;  // Nothing selected (current() would throw)
	switch (current().type) {
		case MenuOption::Type::OPEN_SUBMENU: {
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", current().getName());
			m_state.enter(current().options.size());
			break;
		}
		case MenuOption::Type::CHANGE_VALUE: {
			if (current().value) {
				SpdLogger::debug(LogSystem::LOGGER, "Trying to change value for menu option={}", current().getName());
				if (current().value->getName() == "audio/backend") {
					current().value->setOldValue(current().value->getValue());
				}
				else if (current().value->getName() == "graphic/stereo3d") {
					current().value->setOldValue(current().value->getValue());
				}
				if (dir > 0) ++(*(current().value));
				else if (dir < 0) --(*(current().value));

				if (current().value->getName() == "game/language") {
					auto &value = config["game/language"];
					TranslationEngine::setLanguage(value.getValue(), true);
				} else if (current().value->getName() == "graphic/stereo3d") {
					try {
						SpdLogger::info(LogSystem::OPENGL, "Stereo 3D configuration changed, will reset shaders.");
						game.getWindow().resetShaders();
					} catch (std::exception const& e) {
						SpdLogger::error(LogSystem::OPENGL, "Stereo 3D disabled because shader creation failed. Exception={}", e.what());
						current().value->b() = false; // Disable 3D if shader fails
						throw;
					}
				}
			}
			break;
		}
		case MenuOption::Type::SET_AND_CLOSE:
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", current().getName());
			if (current().value) *(current().value) = current().newValue;
			[[fallthrough]];  // Continuing to CLOSE_SUBMENU is intentional
		case MenuOption::Type::CLOSE_SUBMENU: {
			closeSubmenu();
			break;
		}
		case MenuOption::Type::ACTIVATE_SCREEN: {
			std::string screen = current().newValue.s();
			SpdLogger::debug(LogSystem::LOGGER, "Entering screen={}...", screen);
			clear();
			if (screen.empty()) game.finished();
			else game.activateScreen(screen);
			break;
		}
		case MenuOption::Type::CALLBACK_FUNCTION: {
			SpdLogger::debug(LogSystem::LOGGER, "Selected menu option={}", current().getName());
			// A callback may rebuild its own menu while running.
			if (auto callback = current().callback) callback();
			break;
		}
	}
}

void Menu::clear(bool save_root) {
	if (!save_root) root_options.clear();
	m_state.reset();
}

void Menu::closeSubmenu() {
	m_state.back();
}

void Menu::drawOverlay(Window& window, ThemeInstrumentMenu& theme, DrawIcon const& icon) {
	if (empty()) return;
	auto const& selected = current();
	auto const& items = getOptions();
	auto panel = menus::overlay(dimensions.w(), theme.option_selected.h(), items.size());
	theme.bg.dimensions.middle().center().stretch(dimensions.w(), panel.height);
	theme.bg.draw(window);
	for (auto const& item: items) {
		auto name = item.getName();
		auto& text = &item == &selected ? theme.option_selected : theme.getCachedOption(name);
		text.dimensions.middle(panel.x).center(panel.y);
		text.draw(window, name);
		if (icon) icon(item.value, panel.x, panel.y);
		panel.measure(text.w());
	}
	if (!selected.getComment().empty()) {
		theme.comment.dimensions.middle().screenBottom(icon ? -0.08f : -0.12f);
		theme.comment.draw(window, selected.getComment());
	}
	dimensions.stretch(panel.next_width, panel.height);
}
