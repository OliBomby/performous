#include "players.hh"

#include "configuration.hh"
#include "fs.hh"
#include "libxml++.hh"
#include "log.hh"
#include "unicode.hh"

#include <algorithm>
#include <unicode/stsearch.h>

void Players::load(xmlpp::NodeSet const& n) {
	for (auto const& elem: n) {
		xmlpp::Element& element = dynamic_cast<xmlpp::Element&>(*elem);
		xmlpp::Attribute* a_name = element.get_attribute("name");
		if (!a_name) throw PlayersException("Attribute name not found");
		xmlpp::Attribute* a_id = element.get_attribute("id");
		if (!a_id) throw PlayersException("Attribute id not found");
		std::optional<PlayerId> id;
		try { id = std::stoi(a_id->get_value()); } catch (std::exception&) { }
		xmlpp::NodeSet n2 = element.find("picture");
		std::string picture;
		if (!n2.empty()) // optional picture element
		{
			auto tn = xmlpp::get_first_child_text(dynamic_cast<xmlpp::Element&>(**n2.begin()));
			if (tn) picture = tn->get_content();
		}
		addPlayer(a_name->get_value(), picture, id);
	}
	filter_internal();
}

void Players::save(xmlpp::Element* players) {
	auto entries = m_profiles->entries();
	for (auto index: m_profiles->ordered()) {
		auto const& p = entries.at(index);
		auto player = xmlpp::add_child_element(players, "player");
		player->set_attribute("name", std::string(p.name));
		player->set_attribute("id", std::to_string(p.id));
		if (!p.picture.empty()) {
			auto picture = xmlpp::add_child_element(player, "picture");
			picture->add_child_text(std::string(p.picture));
		}
	}
}

void Players::update() {
	if (m_profiles->dirty()) filter_internal();
}

std::optional<PlayerId> Players::lookup(std::string const& name) const {
	auto found = m_profiles->named(name);
	if (!found.found) return std::nullopt;
	return found.id;
}

std::optional<std::string> Players::lookup(PlayerId const& id) const {
	auto found = m_profiles->find(id);
	if (found.empty()) return std::nullopt;
	return std::string(found.at(0).name);
}

void Players::addPlayer(std::string const& name, std::string const& picture, std::optional<PlayerId> id) {
	auto before = m_profiles->entries().size();
	auto assigned = m_profiles->add(rust::String(name), rust::String(picture), id.has_value(), id.value_or(0));
	if (!picture.empty() && m_profiles->entries().size() != before) {
		try {
			m_picturePaths.emplace(assigned, findFile(fs::path("pictures") / picture));
		} catch (std::runtime_error const& e) {
			SpdLogger::error(LogSystem::DATABASE, "Error finding player picture for player {}, id={}, exception={}.", name, assigned, e.what());
		}
	}
}

void Players::setFilter(std::string const& val) {
	if (m_filter == val) return;
	m_filter = val;
	filter_internal();
}

void Players::filter_internal() {
	auto indices = m_profiles->ordered();
	if (!m_filter.empty()) {
		try {
			auto entries = m_profiles->entries();
			auto filter = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(m_filter));
			icu::ErrorCode error;
			auto end = std::remove_if(indices.begin(), indices.end(), [&](std::size_t index) {
				auto name = icu::UnicodeString::fromUTF8(std::string(entries.at(index).name));
				icu::StringSearch search(filter, name, UnicodeUtil::m_searchCollator.get(), nullptr, error);
				return search.first(error) == USEARCH_DONE;
			});
			indices.truncate(static_cast<std::size_t>(end - indices.begin()));
		} catch (...) {
			indices = m_profiles->ordered();
		}
	}
	auto pos = m_profiles->apply_filter({indices.data(), indices.size()});
	math_cover.reset();
	math_cover.setTarget(static_cast<std::ptrdiff_t>(pos), count());
}

PlayerItem Players::operator[](ssize_t pos) const {
	auto found = m_profiles->at(pos);
	if (found.empty()) return {};
	auto const& p = found.at(0);
	PlayerItem item(p.id);
	item.name = std::string(p.name);
	item.picture = std::string(p.picture);
	auto path = m_picturePaths.find(p.id);
	if (path != m_picturePaths.end()) item.path = path->second;
	return item;
}

void Players::advance(std::ptrdiff_t diff) {
	if (!isEmpty()) math_cover.setTarget(static_cast<std::ptrdiff_t>(m_profiles->advance(diff)), count());
}
