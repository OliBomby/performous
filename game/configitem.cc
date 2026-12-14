#include "configitem.hh"

#include "assets.hh"
#include "i18n.hh"
#include <fmt/format.h>
#include <stdexcept>
#include <utility>

ConfigItemMap config;

ConfigItem::ConfigItem(settings::Entry entry):
  m_step(entry.step), m_min(entry.minimum), m_max(entry.maximum), m_multiplier(entry.multiplier),
  m_unit(entry.unit), m_keyName(entry.name), m_type(entry.kind),
  m_shortDesc(entry.short_desc), m_longDesc(entry.long_desc), m_control(settings::control(entry)) {
	publish();
}

ConfigItem::ConfigItem(bool value): m_type("bool") { m_control.current.flag = value; }
ConfigItem::ConfigItem(int value): m_type("int") { m_control.current.integer = value; }
ConfigItem::ConfigItem(unsigned short value): m_type("uint") { m_control.current.count = value; }
ConfigItem::ConfigItem(float value): m_type("float") { m_control.current.decimal = value; }
ConfigItem::ConfigItem(std::string value): m_type("string") { m_control.append(assets::bytes(value)); }
ConfigItem::ConfigItem(OptionList opts): m_type("option_list") { setValue(opts); }

void ConfigItem::publish() const {
	m_control.notify(m_keyName, m_type);
}

ConfigItem& ConfigItem::incdec(int dir) {
	m_control.advance(m_type, dir, {m_min, m_max, m_step});
	publish();
	return *this;
}

void ConfigItem::apply(settings::Edit const& edit) {
	verifyType(std::string(edit.kind()));
	m_control.adjust(edit, {m_min, m_max, m_step});
	publish();
}

void ConfigItem::reset(bool factory) {
	m_control.reset(factory);
	publish();
}

void ConfigItem::makeSystem() {
	m_control.make_system();
}

bool ConfigItem::isDefault(bool factory) const {
	if (m_type == "option_list") return false;
	if (m_type == "string" || m_type == "string_list" || m_type == "bool" || m_type == "int" || m_type == "uint" || m_type == "float")
		return m_control.is_default(factory);
	throw std::logic_error("ConfigItem::is_default doesn't know type '" + m_type + "'");
}

void ConfigItem::verifyType(std::string const& type) const {
	if (type == m_type)
		return;
	const auto name = getName();
	if (m_type.empty())
		throw std::logic_error("Config item " + name + ", requested_type=" + type + " used in C++ but missing from config schema");

	throw std::logic_error("Config item type mismatch: item=" + name + ", type=" + m_type + ", requested=" + type);
}

int& ConfigItem::i() {
	verifyType("int");
	return m_control.current.integer;
}
int const& ConfigItem::i() const {
	verifyType("int");
	return m_control.current.integer;
}
unsigned short& ConfigItem::ui() {
	verifyType("uint");
	return m_control.current.count;
}
unsigned short const& ConfigItem::ui() const {
	verifyType("uint");
	return m_control.current.count;
}
bool& ConfigItem::b() {
	verifyType("bool");
	return m_control.current.flag;
}
float& ConfigItem::f() {
	verifyType("float");
	return m_control.current.decimal;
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
	m_control.text.clear();
	m_control.text.reserve(list.size());
	for (auto const& value: list) m_control.append(assets::bytes(value));
}

std::string ConfigItem::s() const {
	verifyType("string");
	return nativeString(m_control.text.at(0));
}
std::string ConfigItem::s(std::string const& defaultValue) const {
	auto result = s();
	return result.empty() ? defaultValue : result;
}
ConfigItem::StringList ConfigItem::sl() const {
	verifyType("string_list");
	return nativeList(m_control.text);
}
ConfigItem::OptionList ConfigItem::ol() const {
	verifyType("option_list");
	return nativeList(m_control.text);
}
std::string ConfigItem::so() const {
	verifyType("option_list");
	return nativeString(m_control.text.at(m_control.selection));
}

void ConfigItem::select(unsigned short index) {
	verifyType("option_list");
	m_control.select_option(index);
}

std::string const ConfigItem::getValue() const {
	if (m_getValue) return m_getValue(*this);
	if (m_type == "uint" && ui() < m_control.labels.size()) return getEnumName();
	if (m_type == "int" || m_type == "uint" || m_type == "float")
		return std::string(settings::format_number(m_control.current.number(m_type), m_multiplier, m_step)) + _(m_unit);
	if (m_type == "bool")
		return m_control.current.flag ? _("Enabled") : _("Disabled");
	if (m_type == "string")
		return s();
	if (m_type == "string_list") {
		auto const& fields = m_control.text;
		return fields.size() == 1 ? "{" + nativeString(fields[0]) + "}" : fmt::format(_("{:d} items"), fields.size());
	}
	if (m_type == "option_list")
		return so();

	throw std::logic_error("ConfigItem::getValue doesn't know type '" + m_type + "'");
}

void ConfigItem::addEnum(std::string const& name) {
	verifyType("uint");
	m_min = 0;
	m_max = m_control.add_label(name);
	m_step = 1;
}

void ConfigItem::selectEnum(std::string const& name) {
	verifyType("uint");
	if (!m_control.select_label(name))
		throw std::runtime_error("Enum value " + name + " not found in " + m_shortDesc);
}

std::string const ConfigItem::getEnumName() const {
	auto index = ui();
	return index < m_control.labels.size() ? std::string(m_control.labels[index]) : std::string();
}
