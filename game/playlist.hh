#pragma once

#include "song.hh"
#include "performous-core/src/playlist.rs.h"
#include <atomic>
#include <memory>
#include <mutex>
#include <vector>

class PlayList {
public:
	playlist::Selection dispatch(playlist::List& list, input::Action const& event);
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

	// The web worker never needs to look up or borrow a live screen.
	void notifyRemoteEdit() { m_remoteEdit.store(true); }
	bool takeRemoteEdit() { return m_remoteEdit.exchange(false); }

private:
	std::atomic<bool> m_remoteEdit{false};
	rust::Box<playlist::Queue> m_queue = playlist::new_queue();
	mutable std::mutex m_mutex;
	mutable std::shared_ptr<SongList const> m_snapshot;
};
