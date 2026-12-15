#pragma once

#include "song.hh"
#include "performous-core/src/database.rs.h"
#include "performous-core/src/catalog.rs.h"

#include <optional>
#include <shared_mutex>
#include <stdexcept>
#include <string>

struct SongItemsException: public std::runtime_error {
	using std::runtime_error::runtime_error;
};

using SongId = unsigned;

namespace highscores { struct Book; }

/// Link the persistent catalog to the live songs found by the library scanner.
class SongItems {
public:
	bool load(highscores::Book& book);
	rust::Vec<saved::Song> snapshot() const;
	void load(saved::Records const& records);
	void save(saved::Records& records) const;
	SongId addSongItem(std::string const& artist, std::string const& title, bool broken = false, std::optional<SongId> id = std::nullopt);
	void addSong(SongPtr song);
	void setBroken(SongPtr const& song, bool broken);
	std::optional<SongId> lookup(SongPtr const& song) const { return song ? lookup(*song) : std::nullopt; }
	std::optional<SongId> lookup(Song const& song) const;
	SongId getSongId(SongPtr const& song) const;
	SongPtr getSong(SongId id) const;
	std::optional<std::string> lookup(SongId const& id) const;
	std::size_t size() const;

private:
	mutable std::shared_mutex m_mutex;
	rust::Box<catalog::Catalog> m_catalog = catalog::new_catalog();
};
