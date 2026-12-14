#pragma once

#include "performous-core/src/settings.rs.h"

#include <variant>
#include <map>
#include <string>
#include <vector>
#include <list>
#include <functional>


class ConfigItem {
  public:
	using StringList = std::vector<std::string>; ///< a list of strings
	using OptionList = std::vector<std::string>; ///< a list of string options
	ConfigItem() = default;
	explicit ConfigItem(settings::Entry entry);
	explicit ConfigItem(bool bval);
	explicit ConfigItem(int ival);
	explicit ConfigItem(unsigned short uival);
	explicit ConfigItem(float fval);
	ConfigItem(std::string sval);
	ConfigItem(OptionList opts);

	ConfigItem& operator++() { return incdec(1); } ///< increments config value
	ConfigItem& operator--() { return incdec(-1); } ///< decrements config value
	/// Is the current value the same as the default value (factory setting or system setting)
	bool isDefault(bool factory = false) const;
	std::string getType() const { return m_type; } ///< get the field type
	void setType(std::string const& type) { m_type = type; }
	int& i(); ///< Access integer item
	int const& i() const; ///< Access integer item
	unsigned short& ui(); ///< Access unsigned integer item
	unsigned short const& ui() const; ///< Access unsigned integer item
	bool& b(); ///< Access boolean item
	float& f(); ///< Access floating-point item
	std::string& s(); ///< Access string item
	std::string s(std::string const& defaultValue) const; ///< Access string item
	StringList& sl(); ///< Access stringlist item
	OptionList& ol(); ///< Access optionlist item
	std::string& so(); ///< Access currently selected string option
	void select(unsigned short index); ///< Set optionlist selected item index
	void reset(bool factory = false); ///< Reset to default
	void makeSystem(); ///< Make current value the system default (used when saving system config)
	std::string const& getName() const { return m_keyName; } ///< get the name for this ConfigItem in the schema.
	void setName(std::string const& name) { m_keyName = name; } ///< get the name for this ConfigItem in the schema.
	std::string const& getShortDesc() const { return m_shortDesc; } ///< get the short description for this ConfigItem
	void setDescription(std::string const& text) { m_shortDesc = text; }
	std::string const& getLongDesc() const { return m_longDesc; } ///< get the long description for this ConfigItem
	void setLongDescription(std::string const& text) { m_longDesc = text; }
	void setValue(double value) { m_control.current = settings::scalar(m_type, value); publish(); }
	void setValue(StringList value) { m_text = std::move(value); }
	void setDefaultValue(double value) { m_control.system = settings::scalar(m_type, value); }
	void setFactoryDefaultValue(double value) { m_control.factory = settings::scalar(m_type, value); }
	std::string const getValue() const; ///< Get a human-readable representation of the current value
	std::string const getOldValue() const { return m_oldValue; } ///< Get a human-readable representation of a previous value.
	void setOldValue(std::string const& value) { m_oldValue = value; } ///< Store the current value before changing it, for later comparison.
	void addEnum(std::string const& name); ///< Dynamically adds an enum to all values
	void selectEnum(std::string const& name); ///< Set integer value by enum name
	std::string const getEnumName() const; ///< Returns the selected enum option's text
	std::vector<std::string> getEnum() const { return {m_control.labels.begin(), m_control.labels.end()}; }
	unsigned short getSelection() const { return m_control.selection; }

	void setGetValueFunction(std::function<std::string(ConfigItem const&)> f) { m_getValue = f; }

  private:
	void publish() const;
	void verifyType(std::string const& t) const; ///< throws std::logic_error if t != type
	ConfigItem& incdec(int dir); ///< Increment/decrement by dir steps (must be -1 or 1)

  public:
	double m_step{1};
	double m_min{}, m_max{};
	double m_multiplier{1};
	std::string m_unit;

  private:
	std::string m_keyName; ///< The config key in the schema file.
	std::string m_type;
	std::string m_shortDesc;
	std::string m_longDesc;

	settings::Control m_control{};
	// Paths and device rules may contain native bytes. Keep the mutable
	// std::string references until their desktop consumers move to Rust.
	using Text = std::variant<std::string, StringList>;
	Text m_text, m_systemText, m_factoryText;
	std::string m_oldValue; ///< A previous value, as output by getValue().
	std::function<std::string(ConfigItem const&)> m_getValue;
};

using ConfigItemMap = std::map<std::string, ConfigItem>;
