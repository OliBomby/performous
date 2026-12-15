#include "songitems.hh"
#include "xmlreader.hh"
#include "unicode.hh"
#include "players.hh"
#include "performous-core/src/scores.rs.h"
#include "rust/cxx.h"

#include <mutex>

namespace {
	struct CatalogText final: catalog::Text {
		catalog::Keys collate(rust::Str artist, rust::Str title) const override {
			auto [a, t] = UnicodeUtil::collate({artist.data(), artist.size()}, {title.data(), title.size()});
			return {rust::String(a), rust::String(t)};
		}

		bool equal(rust::Slice<std::uint8_t const> key, rust::Str value) const override {
			return UnicodeUtil::caseEqual({reinterpret_cast<char const*>(key.data()), key.size()}, {value.data(), value.size()}, true);
		}
	};
}

bool SongItems::load(highscores::Book& book) {
	std::unique_lock lock(m_mutex);
	return book.load(*m_catalog, CatalogText{}, profiles::resources(), IcuXmlDecoder{});
}

void SongItems::load(saved::Records const& records) {
	std::unique_lock lock(m_mutex);
	try {
		m_catalog->restore({records.songs.data(), records.songs.size()}, CatalogText{});
	} catch (rust::Error const& e) {
		throw SongItemsException(e.what());
	}
}

rust::Vec<saved::Song> SongItems::snapshot() const {
	std::shared_lock lock(m_mutex);
	return m_catalog->saved_songs();
}

void SongItems::save(saved::Records& records) const {
	records.songs = snapshot();
}

void SongItems::setBroken(SongPtr const& song, bool broken) {
	if (!song) return;
	std::unique_lock lock(m_mutex);
	song->chart.broken = broken;
	m_catalog->set_broken(song, broken);
}

SongId SongItems::addSongItem(std::string const& artist, std::string const& title, bool broken, std::optional<SongId> id) {
	std::unique_lock lock(m_mutex);
	try {
		return m_catalog->add(artist, title, broken, id.has_value(), id.value_or(0), CatalogText{});
	} catch (rust::Error const& e) {
		throw SongItemsException(e.what());
	}
}

void SongItems::addSong(SongPtr song) {
	if (!song) throw SongItemsException("Cannot link a null song");
	std::unique_lock lock(m_mutex);
	auto& chart = song->chart;
	try {
		chart.broken = m_catalog->link(chart, std::move(song), CatalogText{});
	} catch (rust::Error const& e) {
		throw SongItemsException(e.what());
	}
}

std::optional<SongId> SongItems::lookup(Song const& song) const {
	std::shared_lock lock(m_mutex);
	auto match = m_catalog->lookup(song.chart, CatalogText{});
	return match.found ? std::optional<SongId>(match.id) : std::nullopt;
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
