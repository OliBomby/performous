#include "players.hh"
#include "assets.hh"
#include "log.hh"
#include "unicode.hh"

#include <algorithm>
#include <unicode/stsearch.h>

void profiles::load(Profiles& players, rust::Vec<saved::Player> records) {
	auto first = players.entries().size();
	players.restore(std::move(records));
	auto count = players.entries().size();
	for (auto i = first; i < count; ++i) {
		auto entries = players.entries();
		auto const& player = entries.at(i);
		if (player.picture.empty()) continue;
		auto id = player.id;
		try {
			auto path = findFile(fs::path("pictures") / std::string(player.picture));
			players.resolve_picture(id, assets::bytes(path.u8string()));
		} catch (std::runtime_error const& e) {
			SpdLogger::error(LogSystem::DATABASE, "Error finding player picture for player {}, id={}, exception={}.", std::string(player.name), id, e.what());
		}
	}
	players.show_all();
}

void profiles::filter(Profiles& players, rust::Str text) {
	if (text.empty()) return players.show_all();
	auto indices = players.ordered();
	try {
		auto entries = players.entries();
		auto term = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(std::string(text)));
		icu::ErrorCode error;
		auto end = std::remove_if(indices.begin(), indices.end(), [&](std::size_t index) {
			auto name = icu::UnicodeString::fromUTF8(std::string(entries.at(index).name));
			icu::StringSearch search(term, name, UnicodeUtil::m_searchCollator.get(), nullptr, error);
			return search.first(error) == USEARCH_DONE;
		});
		indices.truncate(static_cast<std::size_t>(end - indices.begin()));
	} catch (...) {
		return players.show_all();
	}
	players.apply_filter({indices.data(), indices.size()});
}
