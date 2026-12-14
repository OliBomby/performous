#pragma once

#include "opengl_text.hh"
#include "configuration.hh"
#include "performous-core/src/menu.rs.h"
#include <cstdint>
#include <functional>
#include <memory>
#include <string>
#include <vector>

class Texture;
class ThemeInstrumentMenu;
class MenuOption;
class Menu;

typedef std::vector<MenuOption> MenuOptions;
typedef std::function<void ()> MenuOptionCallback;

/// Struct for menu options
class MenuOption {
public:
	enum class Type { CLOSE_SUBMENU, CHANGE_VALUE, SET_AND_CLOSE, ACTIVATE_SCREEN, CALLBACK_FUNCTION } type;

	/// Construct a menu option. Default function is to close the menu.
	/// @param nm Name (menu item title)
	/// @param comm Comment
	MenuOption(const std::string& nm, const std::string& comm);

	MenuOption(const MenuOption&) = delete;
	MenuOption &operator=(const MenuOption&) = delete;

	MenuOption(MenuOption&&) = default;
	MenuOption &operator=(MenuOption&&) = default;

	/// Make the option change values of a ConfigItem.
	void changer(ConfigItem& val, std::string virtOptName = {}) {
		type = Type::CHANGE_VALUE;
		value = &val;
		if (!virtOptName.empty()) { virtualName = virtOptName; }
	}
	/// Make the option set a given value for ConfigItem and close the menu.
	void setter(ConfigItem& val, ConfigItem newval) { type = Type::SET_AND_CLOSE; value = &val; newValue = newval; }
	/// Make the option activate a screeen
	void screen(std::string const& scrn) { type = Type::ACTIVATE_SCREEN; newValue = scrn; }
	/// Make the option call a callback
	void call(MenuOptionCallback f) { type = Type::CALLBACK_FUNCTION; callback = f; }
	/// Sets name to follow a reference
	void setDynamicName(std::string& nm) { namePtr = &nm; }
	/// Sets comment to follow a reference
	void setDynamicComment(std::string& comm) { commentPtr = &comm; }
	/// Return name
	std::string getName() const;
	/// Return virtual name (for options living only inside the screen)
	std::string getVirtName() const;
	/// Return comment
	const std::string& getComment() const;
	/// Check if this option can be selected
	bool isActive() const;
	ConfigItem* value;  ///< Setting to be adjusted
	ConfigItem newValue;  ///< Value to be set or screen name
	MenuOptionCallback callback;  ///< Callback function
private:
	std::string virtualName; ///< Non-localized name for referring to options that exist only on-screen.
	std::string name;        ///< Option name (it will be displayed as this)
	std::string comment;     ///< Extended information about the option displayed usually when selected
	std::string* namePtr;    ///< Optional pointer to dynamically changing name
	std::string* commentPtr; ///< Optional pointer to dynamically changing comment
};

class Game;
class Audio;
union SDL_Event;

void menuSettingsKey(Game& game, menus::Style style, SDL_Event const& event, unsigned depth = 0, ConfigItem* value = nullptr);
void changeMenuValue(Game& game, ConfigItem& value, int direction);

/// Menu for selecting difficulty etc.
class Menu {
public:
	/// constructor
	Menu();
	/// add a menu option, returns the one added
	MenuOption &add(MenuOption opt);
	/// move the selection
	void move(int dir = 1);
	/// set selection
	void select(unsigned sel);
	/// adjust the selected value
	void action(Game &game, int dir = 1);
	void navigate(Game& game, Audio& audio, menus::Style style, input::NavButton button);
	/// clear items
	void clear(bool save_root = false);
	/// closes submenu or if in root menu, closes the whole menu
	void closeSubmenu();

	bool empty() const { return getOptions().empty(); }
	bool isOpen() const { return m_state.open; }
	void open() { m_state.open = true; }
	void close() { m_state.open = false; }
	void toggle() { m_state.open = !m_state.open; }
	void moveToLast() { m_state.last(getOptions().size()); }

	unsigned curIndex() const { return m_state.selected; }
	MenuOption& current() { return root_options.at(curIndex()); }
	MenuOption& back() { return root_options.back(); }
	MenuOptions::const_iterator begin() const { return getOptions().begin(); }
	MenuOptions::const_iterator end() const { return getOptions().end(); }
	MenuOptions const& getOptions() const { return root_options; }
	menus::Layout layout(menus::Style style, double depth, double selection) const;

	using DrawIcon = std::function<void(ConfigItem const*, float, float)>;
	void drawOverlay(Window& window, ThemeInstrumentMenu& theme, DrawIcon const& icon = {});
	Dimensions dimensions;

private:
	MenuOptions root_options;
	menus::State m_state;
};
