#pragma once

#include "performous-core/src/settings.rs.h"

#include <map>
#include <string>
#include <vector>
#include <string_view>


class ConfigItem {
  public:
	using StringList = std::vector<std::string>; ///< a list of strings
	using OptionList = std::vector<std::string>; ///< a list of string options
	ConfigItem(): m_item(settings::blank_item("")) {}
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
	bool adjustable() const { return m_item.adjustable(); }
	bool shouldSave(std::string const& key, bool system) const { return m_item.should_save(key, system); }
	std::string getType() const { return std::string(m_item.kind); } ///< get the field type
	void setType(std::string const& type) { m_item.kind = type; }
	int& i(); ///< Access integer item
	int const& i() const; ///< Access integer item
	unsigned short& ui(); ///< Access unsigned integer item
	unsigned short const& ui() const; ///< Access unsigned integer item
	bool& b(); ///< Access boolean item
	float& f(); ///< Access floating-point item
	std::string s() const; ///< Access string item
	std::string s(std::string const& defaultValue) const; ///< Access string item
	StringList sl() const; ///< Access stringlist item
	OptionList ol() const; ///< Access optionlist item
	std::string so() const; ///< Access currently selected string option
	void select(unsigned short index); ///< Set optionlist selected item index
	void apply(settings::Edit const& edit);
	void reset(bool factory = false); ///< Reset to default
	void makeSystem(); ///< Make current value the system default (used when saving system config)
	std::string getName() const { return std::string(m_item.name); } ///< get the name for this ConfigItem in the schema.
	void setName(std::string const& name) { m_item.name = name; } ///< get the name for this ConfigItem in the schema.
	std::string getShortDesc() const { return std::string(m_item.short_desc); } ///< get the short description for this ConfigItem
	void setDescription(std::string const& text) { m_item.short_desc = text; }
	std::string getLongDesc() const { return std::string(m_item.long_desc); } ///< get the long description for this ConfigItem
	void setLongDescription(std::string const& text) { m_item.long_desc = text; }
	void setValue(double value) { m_item.set_number(value); }
	void setValue(StringList const& value);
	settings::Control& listControl() { verifyType("string_list"); return m_item.value; }
	settings::Output storedValue(std::string const& name) const { return m_item.value.stored_value(name, m_item.kind); }
	void setDefaultValue(double value) { m_item.value.system = settings::scalar(m_item.kind, value); }
	void setFactoryDefaultValue(double value) { m_item.value.factory = settings::scalar(m_item.kind, value); }
	std::string const getValue() const; ///< Get a human-readable representation of the current value
	std::string const getOldValue() const { return std::string(m_item.previous); } ///< Get a human-readable representation of a previous value.
	void setOldValue(std::string const& value) { m_item.previous = value; } ///< Store the current value before changing it, for later comparison.
	void addEnum(std::string const& name); ///< Dynamically adds an enum to all values
	void selectEnum(std::string const& name); ///< Set integer value by enum name
	std::string const getEnumName() const; ///< Returns the selected enum option's text
	std::vector<std::string> getEnum() const { return {m_item.value.labels.begin(), m_item.value.labels.end()}; }
	unsigned short getSelection() const { return m_item.value.selection; }

	void setBounds(settings::Bounds bounds) { m_item.bounds = bounds; }
	using ValueFunction = std::string (*)(ConfigItem const&);
	void setGetValueFunction(ValueFunction f) { m_getValue = f; }

  private:
	void verifyType(std::string_view type) const;
	ConfigItem& incdec(int dir);

	settings::Item m_item;
	ValueFunction m_getValue = nullptr;
};

using ConfigItemMap = std::map<std::string, ConfigItem>;
