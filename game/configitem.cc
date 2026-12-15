#include "configitem.hh"

#include "assets.hh"
#include "i18n.hh"
#include "rust/cxx.h"
#include <fmt/format.h>
#include <stdexcept>
#include <utility>

ConfigItemMap config;

ConfigItem::ConfigItem(settings::Entry entry): m_item(settings::item(std::move(entry))) {}
ConfigItem::ConfigItem(bool value): m_item(settings::blank_item("bool")) { m_item.value.current.flag = value; }
ConfigItem::ConfigItem(int value): m_item(settings::blank_item("int")) { m_item.value.current.integer = value; }
ConfigItem::ConfigItem(unsigned short value): m_item(settings::blank_item("uint")) { m_item.value.current.count = value; }
ConfigItem::ConfigItem(float value): m_item(settings::blank_item("float")) { m_item.value.current.decimal = value; }
ConfigItem::ConfigItem(std::string value): m_item(settings::blank_item("string")) { m_item.value.append(assets::bytes(value)); }
ConfigItem::ConfigItem(OptionList opts): m_item(settings::blank_item("option_list")) { setValue(opts); }

ConfigItem& ConfigItem::incdec(int dir) {
	m_item.change(dir);
	return *this;
}

void ConfigItem::apply(settings::Edit const& edit) {
	verifyType(std::string(edit.kind()));
	m_item.edit(edit);
}

void ConfigItem::reset(bool factory) { m_item.restore(factory); }
void ConfigItem::makeSystem() { m_item.value.make_system(); }

bool ConfigItem::isDefault(bool factory) const {
	try { return m_item.at_default(factory); }
	catch (rust::Error const& e) { throw std::logic_error(e.what()); }
}

void ConfigItem::verifyType(std::string_view type) const {
	if (type == std::string_view(m_item.kind.data(), m_item.kind.size())) return;
	if (m_item.kind.empty())
		throw std::logic_error("Config item " + getName() + ", requested_type=" + std::string(type) + " used in C++ but missing from config schema");
	throw std::logic_error("Config item type mismatch: item=" + getName() + ", type=" + getType() + ", requested=" + std::string(type));
}

int& ConfigItem::i() {
	verifyType("int");
	return m_item.value.current.integer;
}
int const& ConfigItem::i() const {
	verifyType("int");
	return m_item.value.current.integer;
}
unsigned short& ConfigItem::ui() {
	verifyType("uint");
	return m_item.value.current.count;
}
unsigned short const& ConfigItem::ui() const {
	verifyType("uint");
	return m_item.value.current.count;
}
bool& ConfigItem::b() {
	verifyType("bool");
	return m_item.value.current.flag;
}
float& ConfigItem::f() {
	verifyType("float");
	return m_item.value.current.decimal;
}
namespace {
	std::string nativeString(settings::Field const& field) {
		return {field.bytes.begin(), field.bytes.end()};
	}
	ConfigItem::StringList nativeList(rust::Vec<settings::Field> const& fields) {
		ConfigItem::StringList list;
		list.reserve(fields.size());
		for (auto const& field: fields) list.push_back(nativeString(field));
		return list;
	}
}

void ConfigItem::setValue(StringList const& list) {
	m_item.value.text.clear();
	m_item.value.text.reserve(list.size());
	for (auto const& value: list) m_item.value.append(assets::bytes(value));
}

std::string ConfigItem::s() const {
	verifyType("string");
	return nativeString(m_item.value.text.at(0));
}
std::string ConfigItem::s(std::string const& defaultValue) const {
	auto result = s();
	return result.empty() ? defaultValue : result;
}
ConfigItem::StringList ConfigItem::sl() const {
	verifyType("string_list");
	return nativeList(m_item.value.text);
}
ConfigItem::OptionList ConfigItem::ol() const {
	verifyType("option_list");
	return nativeList(m_item.value.text);
}
std::string ConfigItem::so() const {
	verifyType("option_list");
	return nativeString(m_item.value.text.at(m_item.value.selection));
}

void ConfigItem::select(unsigned short index) {
	verifyType("option_list");
	m_item.value.select_option(index);
}

std::string const ConfigItem::getValue() const {
	if (m_getValue) return m_getValue(*this);
	using settings::DisplayMode;
	try {
		auto display = m_item.display();
		switch (display.mode) {
			case DisplayMode::Enabled: return _("Enabled");
			case DisplayMode::Disabled: return _("Disabled");
			case DisplayMode::Count: return fmt::format(_("{:d} items"), m_item.value.text.size());
			case DisplayMode::Number: return std::string(display.bytes.begin(), display.bytes.end()) + _(std::string(m_item.unit));
			case DisplayMode::Literal: return {display.bytes.begin(), display.bytes.end()};
		}
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
	throw std::logic_error("Invalid config display mode");
}

void ConfigItem::addEnum(std::string const& name) {
	verifyType("uint");
	m_item.add_enum(name);
}

void ConfigItem::selectEnum(std::string const& name) {
	verifyType("uint");
	if (!m_item.value.select_label(name))
		throw std::runtime_error("Enum value " + name + " not found in " + getShortDesc());
}

std::string const ConfigItem::getEnumName() const {
	verifyType("uint");
	return std::string(m_item.enum_name());
}
