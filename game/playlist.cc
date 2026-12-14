#include "playlist.hh"
#include <algorithm>
#include <random>

playlist::Selection PlayList::dispatch(playlist::List& list, input::Action const& event) {
	std::lock_guard<std::mutex> lock(m_mutex);
	auto result = m_queue->dispatch(list, event.button, event.menu);
	if (result.changed) m_snapshot.reset();
	return result;
}

void PlayList::addSong(std::shared_ptr<Song> song) {
	std::lock_guard<std::mutex> l(m_mutex);
	m_queue->push(std::move(song));
	m_snapshot.reset();
}

std::shared_ptr<Song> PlayList::getSong(unsigned index) {
	std::lock_guard<std::mutex> l(m_mutex);
	auto song = m_queue->take(index);
	if (song) m_snapshot.reset();
	return song;
}

std::shared_ptr<PlayList::SongList const> PlayList::snapshot() const {
	std::lock_guard<std::mutex> l(m_mutex);
	if (!m_snapshot) {
		auto view = std::make_shared<SongList>();
		auto songs = m_queue->entries();
		view->reserve(songs.size());
		for (auto const& entry: songs) view->push_back(entry.song);
		m_snapshot = std::move(view);
	}
	return m_snapshot;
}

size_t PlayList::size() const {
	std::lock_guard<std::mutex> l(m_mutex);
	return m_queue->entries().size();
}

void PlayList::shuffle() {
	std::lock_guard<std::mutex> l(m_mutex);
	auto range = m_queue->shuffle_range();
	std::shuffle(range.data(), range.data() + range.size(), std::mt19937(std::random_device()()));
	m_snapshot.reset();
}

void PlayList::clear() {
	std::lock_guard<std::mutex> l(m_mutex);
	m_queue->clear();
	m_snapshot.reset();
}

bool PlayList::removeSong(unsigned index) {
	std::lock_guard<std::mutex> l(m_mutex);
	if (!m_queue->remove(index)) return false;
	m_snapshot.reset();
	return true;
}

void PlayList::swap(unsigned index1, unsigned index2) {
	std::lock_guard<std::mutex> l(m_mutex);
	m_queue->swap(index1, index2);
	m_snapshot.reset();
}

void PlayList::move(unsigned fromIndex, unsigned toIndex) {
	std::lock_guard<std::mutex> l(m_mutex);
	m_queue->move_song(fromIndex, toIndex);
	m_snapshot.reset();
}
