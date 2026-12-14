#include "players.hh"

#include "configuration.hh"
#include "fs.hh"
#include "log.hh"
#include "unicode.hh"

#include <algorithm>
#include <unicode/stsearch.h>

void Players::load(saved::Records const& records) {
	for (auto const& p: records.players) {
		std::optional<PlayerId> id;
		if (p.has_id) id = p.id;
		addPlayer(std::string(p.name), std::string(p.picture), id);
	}
	filter_internal();
}

void Players::save(saved::Records& records) const {
	auto entries = m_profiles->entries();
	records.players.reserve(entries.size());
	for (auto index: m_profiles->ordered()) {
		auto const& p = entries.at(index);
		records.players.push_back({p.id, true, p.name, p.picture});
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
