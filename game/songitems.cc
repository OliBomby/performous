#include "songitems.hh"
#include "unicode.hh"
#include "rust/cxx.h"

#include <mutex>
#include <string_view>

namespace {
	bool isBroken(catalog::Record const& record) {
		return record.song ? record.song->isBroken() : record.broken;
	}

	SongId insert(catalog::Catalog& songs, std::string const& artist, std::string const& title, bool broken, std::optional<SongId> id) {
		songMetadata metadata{{"artist", artist}, {"title", title}};
		UnicodeUtil::collate(metadata);
		try {
			return songs.insert(rust::String(metadata["artist"]), rust::String(metadata["title"]), broken, id.has_value(), id.value_or(0));
		} catch (rust::Error const& e) {
			throw SongItemsException(e.what());
		}
	}

	std::optional<SongId> match(catalog::Catalog const& songs, Song const& song) {
		auto records = songs.records();
		auto const& artist = song.collateByArtistOnly;
		auto const& title = song.collateByTitleOnly;
		for (auto i: songs.candidates(artist.size(), title.size())) {
			auto const& r = records.at(i);
			if (UnicodeUtil::caseEqual(artist, {r.artist.data(), r.artist.size()}, true) &&
				UnicodeUtil::caseEqual(title, {r.title.data(), r.title.size()}, true)) return r.id;
		}
		return std::nullopt;
	}
}

void SongItems::load(xmlpp::NodeSet const& nodes) {
	for (auto node: nodes) {
		auto& element = dynamic_cast<xmlpp::Element&>(*node);
		auto id = element.get_attribute("id");
		if (!id) throw SongItemsException("No attribute id");
		auto artist = element.get_attribute("artist");
		if (!artist) throw SongItemsException("No attribute artist");
		auto title = element.get_attribute("title");
		if (!title) throw SongItemsException("No attribute title");
		auto broken = element.get_attribute("broken");
		addSongItem(artist->get_value(), title->get_value(), broken && broken->get_value() == "true", std::stoi(id->get_value()));
	}
}

void SongItems::save(xmlpp::Element* songs) {
	std::shared_lock lock(m_mutex);
	auto records = m_catalog->records();
	for (auto i: m_catalog->ordered()) {
		auto const& song = records.at(i);
		auto element = xmlpp::add_child_element(songs, "song");
		element->set_attribute("id", std::to_string(song.id));
		element->set_attribute("artist", std::string(song.artist));
		element->set_attribute("title", std::string(song.title));
		element->set_attribute("broken", isBroken(song) ? "true" : "false");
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
	if (!id) id = insert(*m_catalog, song->artist, song->title, false, {});
	bool broken = isBroken(m_catalog->find(*id).at(0));
	song->setBroken(broken);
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
	if (r.song) return r.song->artist + " - " + r.song->title;
	return std::string(r.artist) + " - " + std::string(r.title);
}

std::size_t SongItems::size() const {
	std::shared_lock lock(m_mutex);
	return m_catalog->records().size();
}
