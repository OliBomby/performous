#include "configitem.hh"

#include "i18n.hh"
#include <fmt/format.h>
#include <stdexcept>
#include <utility>

ConfigItemMap config;

ConfigItem::ConfigItem(settings::Entry entry):
  m_step(entry.step), m_min(entry.minimum), m_max(entry.maximum), m_multiplier(entry.multiplier),
  m_unit(entry.unit), m_keyName(entry.name), m_type(entry.kind),
  m_shortDesc(entry.short_desc), m_longDesc(entry.long_desc), m_control(settings::control(entry)) {
	if (m_type == "string" || m_type == "string_list" || m_type == "option_list") {
		auto text = [&](settings::Value const& value) -> Text {
			if (m_type == "string") return std::string(value.strings.at(0));
			return StringList(value.strings.begin(), value.strings.end());
		};
		m_text = text(entry.current);
		m_systemText = text(entry.system);
		m_factoryText = text(entry.factory);
	}
	publish();
}

ConfigItem::ConfigItem(bool value): m_type("bool") { m_control.current.flag = value; }
ConfigItem::ConfigItem(int value): m_type("int") { m_control.current.integer = value; }
ConfigItem::ConfigItem(unsigned short value): m_type("uint") { m_control.current.count = value; }
ConfigItem::ConfigItem(float value): m_type("float") { m_control.current.decimal = value; }
ConfigItem::ConfigItem(std::string value): m_type("string"), m_text(std::move(value)) {}
ConfigItem::ConfigItem(OptionList opts): m_type("option_list"), m_text(std::move(opts)) {}

void ConfigItem::publish() const {
	m_control.notify(m_keyName, m_type);
}

ConfigItem& ConfigItem::incdec(int dir) {
	m_control.advance(m_type, dir, {m_min, m_max, m_step}, m_type == "option_list" ? ol().size() : 0);
	publish();
	return *this;
}

void ConfigItem::reset(bool factory) {
	m_control.reset(factory);
	m_text = factory ? m_factoryText : m_systemText;
	publish();
}

void ConfigItem::makeSystem() {
	m_control.system = m_control.current;
	m_systemText = m_text;
}

bool ConfigItem::isDefault(bool factory) const {
	if (m_type == "option_list") return false;
	if (m_type == "string" || m_type == "string_list") return m_text == (factory ? m_factoryText : m_systemText);
	if (m_type == "bool" || m_type == "int" || m_type == "uint" || m_type == "float")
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
std::string& ConfigItem::s() {
	verifyType("string");
	return std::get<std::string>(m_text);
}
std::string ConfigItem::s(std::string const& defaultValue) const {
	verifyType("string");

	auto const result = std::get<std::string>(m_text);

	return result.empty() ? defaultValue : result;
}
ConfigItem::StringList& ConfigItem::sl() {
	verifyType("string_list");
	return std::get<StringList>(m_text);
}
ConfigItem::OptionList& ConfigItem::ol() {
	verifyType("option_list");
	return std::get<OptionList>(m_text);
}
std::string& ConfigItem::so() {
	verifyType("option_list");
	return std::get<OptionList>(m_text).at(m_control.selection);
}

void ConfigItem::select(unsigned short index) {
	verifyType("option_list");
	m_control.select_option(index, ol().size());
}

std::string const ConfigItem::getValue() const {
	if (m_getValue) return m_getValue(*this);
	if (m_type == "uint" && ui() < m_control.labels.size()) return getEnumName();
	if (m_type == "int" || m_type == "uint" || m_type == "float")
		return std::string(settings::format_number(m_control.current.number(m_type), m_multiplier, m_step)) + _(m_unit);
	if (m_type == "bool")
		return m_control.current.flag ? _("Enabled") : _("Disabled");
	if (m_type == "string")
		return std::get<std::string>(m_text);
	if (m_type == "string_list") {
		StringList const& sl = std::get<StringList>(m_text);
		return sl.size() == 1 ? "{" + sl[0] + "}" : fmt::format(_("{:d} items"), sl.size());
	}
	if (m_type == "option_list")
		return std::get<OptionList>(m_text).at(m_control.selection);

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
