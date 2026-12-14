#pragma once

#include "animvalue.hh"
#include "fs.hh"
#include "screen.hh"
#include "song.hh"
#include "performous-core/src/browser.rs.h"

#include "performous-core/src/library.rs.h"
#include <cstddef>
#include <cstdint>
#include <memory>
#include <mutex>
#include <thread>
#include <vector>
#include <shared_mutex>

class Game;
class Song;
class Database;

/// songs class for songs screen
class Songs {
  public:
	Songs(const Songs&) = delete;
	const Songs& operator=(const Songs&) = delete;
	/// constructor
	Songs(Database& database, std::string const& songlist = std::string());
	~Songs();
	/// updates filtered songlist
	void update();
	/// reloads songlist
	void reload();
	/// array access
	SongPtr const& operator[](std::size_t pos) const { return m_view.at(m_browser->visible().at(pos)).song; }
	/// number of songs
	size_t size() const { return m_browser->visible().size(); }
	/// true if empty
	bool empty() const { return m_browser->visible().empty(); }
	/// advances to next song
	void advance(int diff);
	/// sets to a specified song index
	void setToTarget(int target);
	/// get current id
	std::ptrdiff_t currentId() const { return static_cast<std::ptrdiff_t>(m_browser->target()); }
	/// gets current position
	double currentPosition() { return math_cover.getValue(); }
	/// gets current velocity
	double currentVelocity() const { return math_cover.getVelocity(); }
	/// sets margins for animation
	void setAnimMargins(double left, double right) { math_cover.setMargins(left, right); }
	/// @return current song
	std::shared_ptr<Song> currentPtr() const;
	/// @return current song
	Song& current();
	/// @return current Song
	Song const& current() const;
	/// filters songlist by regular expression
	void setFilter(std::string const& regex);
	/// Get the current song type filter number
	unsigned short typeNum() const { return m_browser->kind(); }
	/// Description of the current song type filter
	std::string typeDesc() const;
	enum class SortChange : int { BACK = -1, RESET = 0, FORWARD = 1};
	/// Change song type filter (diff is normally -1 or 1; 0 has special meaning of reset)
	void typeChange(SortChange diff);
	/// Cycle song type filters by filter category (0 = none, 1..4 = different categories)
	void typeCycle(unsigned short cat);
	unsigned short sortNum() const { return static_cast<unsigned short>(m_browser->order()); }
	/// Description of the current sort mode
	std::string getSortDescription() const;
	/// Change sorting mode (diff is normally -1 or 1)
	void sortChange(Game&, SortChange diff);
	void sortSpecificChange(unsigned short sortOrder, bool descending = false);
	bool doneLoading() const { return m_progress->done(); }
	bool takeLoadNotice() { return m_progress->take_notice(); }
	size_t loadedSongs() const { std::shared_lock lock(m_mutex); return m_store->count(); }
	/// Keep a UI operation or a web query on a single view of the list.
	std::unique_lock<std::mutex> lockBrowser() { return std::unique_lock<std::mutex>(m_browserMutex); }

  private:
	using View = rust::Vec<library::Live>;
	rust::Box<library::Refresh> loadCache();

	void dumpSongs_internal();
	void reload_internal();
	void reload_internal(fs::path const& p, library::Refresh& cache);
	void filter_internal();
	void arrange(View const& source, bool refresh, bool descending);
	void syncTarget();

	std::string m_songlist;
	// The loading thread and browser exchange snapshots under m_mutex.
	// The old view keeps its songs alive throughout a reload.
	rust::Box<library::Progress> m_progress = library::progress();
	rust::Box<library::Store> m_store = library::store();
	View m_view;
	rust::Box<browser::Browser> m_browser;
	std::mutex m_browserMutex;
	bool m_firstUpdate = true;
	AnimValue m_updateTimer;
	AnimAcceleration math_cover;
	std::string m_filter;
	Database & m_database;
	std::thread m_thread;
	mutable std::shared_mutex m_mutex;
};
