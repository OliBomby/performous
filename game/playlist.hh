#pragma once

#include "song.hh"
#include "performous-core/src/playlist.rs.h"
#include <memory>
#include <mutex>
#include <vector>

class PlayList {
public:
	using SongList = std::vector<std::shared_ptr<Song>>;
	void addSong(std::shared_ptr<Song> song);
	std::shared_ptr<Song> getNext() { return getSong(0); }
	std::shared_ptr<Song> getSong(unsigned index);
	/// Keep the same view for an entire frame, even when web requests edit the queue.
	std::shared_ptr<SongList const> snapshot() const;
	SongList getList() const { return *snapshot(); }
	bool isEmpty() const { return size() == 0; }
	size_t size() const;
	void shuffle();
	void clear();
	bool removeSong(unsigned index);
	void swap(unsigned index1, unsigned index2);
	void move(unsigned fromIndex, unsigned toIndex);

private:
	rust::Box<playlist::Queue> m_queue = playlist::new_queue();
	mutable std::mutex m_mutex;
	mutable std::shared_ptr<SongList const> m_snapshot;
};
