#include "songitems.hh"
#include "unicode.hh"
#include "rust/cxx.h"

#include <mutex>
#include <string_view>

namespace {
	bool isBroken(catalog::Record const& record) {
		return record.song ? record.song->chart.broken : record.broken;
	}

	SongId insert(catalog::Catalog& songs, std::string const& artist, std::string const& title, bool broken, std::optional<SongId> id) {
		auto [artistKey, titleKey] = UnicodeUtil::collate(artist, title);
		try {
			return songs.insert(rust::String(artistKey), rust::String(titleKey), broken, id.has_value(), id.value_or(0));
		} catch (rust::Error const& e) {
			throw SongItemsException(e.what());
		}
	}

	std::optional<SongId> match(catalog::Catalog const& songs, Song const& song) {
		auto records = songs.records();
		auto const& keys = song.chart.keys;
		std::string_view artist(reinterpret_cast<char const*>(keys.by_artist.data()), keys.artist_len);
		std::string_view title(reinterpret_cast<char const*>(keys.by_title.data()), keys.title_len);
		for (auto i: songs.candidates(artist.size(), title.size())) {
			auto const& r = records.at(i);
			if (UnicodeUtil::caseEqual(artist, {r.artist.data(), r.artist.size()}, true) &&
				UnicodeUtil::caseEqual(title, {r.title.data(), r.title.size()}, true)) return r.id;
		}
		return std::nullopt;
	}
}

void SongItems::load(saved::Records const& records) {
	for (auto const& s: records.songs)
		addSongItem(std::string(s.artist), std::string(s.title), s.broken, s.id);
}

void SongItems::save(saved::Records& records) const {
	std::shared_lock lock(m_mutex);
	auto songs = m_catalog->records();
	records.songs.reserve(songs.size());
	for (auto i: m_catalog->ordered()) {
		auto const& s = songs.at(i);
		records.songs.push_back({s.id, s.artist, s.title, isBroken(s)});
	}
}

SongId SongItems::addSongItem(std::string const& artist, std::string const& title, bool broken, std::optional<SongId> id) {
	std::unique_lock lock(m_mutex);
	return insert(*m_catalog, artist, title, broken, id);
}

void SongItems::addSong(SongPtr song) {
	if (!song) throw SongItemsException("Cannot link a null song");
	std::unique_lock lock(m_mutex);
	auto id = match(*m_catalog, *song);
	if (!id) id = insert(*m_catalog, std::string(song->chart.info.artist), std::string(song->chart.info.title), false, {});
	bool broken = isBroken(m_catalog->find(*id).at(0));
	song->chart.broken = broken;
	if (!m_catalog->attach(*id, std::move(song), broken)) throw SongItemsException("Failed to link song");
}

std::optional<SongId> SongItems::lookup(Song const& song) const {
	std::shared_lock lock(m_mutex);
	return match(*m_catalog, song);
}

SongId SongItems::getSongId(SongPtr const& song) const {
	std::shared_lock lock(m_mutex);
	try {
		return m_catalog->identify(song);
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
}

SongPtr SongItems::getSong(SongId id) const {
	std::shared_lock lock(m_mutex);
	auto found = m_catalog->find(id);
	return found.empty() ? SongPtr{} : found.at(0).song;
}

std::optional<std::string> SongItems::lookup(SongId const& id) const {
	std::shared_lock lock(m_mutex);
	auto found = m_catalog->find(id);
	if (found.empty()) return std::nullopt;
	auto const& r = found.at(0);
	if (r.song) return fmt::format("{} - {}", r.song->chart.info.artist, r.song->chart.info.title);
	return std::string(r.artist) + " - " + std::string(r.title);
}

std::size_t SongItems::size() const {
	std::shared_lock lock(m_mutex);
	return m_catalog->records().size();
}
