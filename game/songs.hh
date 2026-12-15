#pragma once

#include "fs.hh"
#include "screen.hh"
#include "song.hh"
#include "performous-core/src/browser.rs.h"

#include "performous-core/src/library.rs.h"
#include <cstddef>
#include <cstdint>
#include <memory>
#include <vector>

class Game;
class Database;

/// songs class for songs screen
class Songs {
  public:
	Songs(const Songs&) = delete;
	const Songs& operator=(const Songs&) = delete;
	/// constructor
	Songs(Database& database, std::string const& songlist = std::string());
	/// updates filtered songlist
	void update();
	void preview(browser::Screen& picker, browser::Controls& host, playback::Output const& output);
	/// reloads songlist
	void reload();
	/// array access
	SongPtr const& operator[](std::size_t pos) const { return m_browser->rows().at(m_browser->visible().at(pos)).song; }
	/// number of songs
	size_t size() const { return m_browser->visible().size(); }
	/// true if empty
	bool empty() const { return m_browser->visible().empty(); }
	void control(browser::Screen& picker, input::Action const& event, browser::Controls& host, playback::Output const& output);
	bool keyInput(browser::Screen& picker, desktop::ScreenInput const& event);
	/// sets to a specified song index
	void setToTarget(int target);
	/// get current id
	std::ptrdiff_t currentId() const { return static_cast<std::ptrdiff_t>(m_browser->target()); }
	/// @return current song
	std::shared_ptr<Song> currentPtr() const;
	/// @return current song
	Song& current();
	/// @return current Song
	Song const& current() const;
	/// Match the query with the active ICU collator.
	void setFilter(rust::Str query);
	/// Get the current song type filter number
	unsigned short typeNum() const { return m_browser->kind(); }
	enum class SortChange : int { BACK = -1, RESET = 0, FORWARD = 1};
	/// Change song type filter (diff is normally -1 or 1; 0 has special meaning of reset)
	void typeChange(SortChange diff);
	unsigned short sortNum() const { return static_cast<unsigned short>(m_browser->order()); }
	void sortSpecificChange(unsigned short sortOrder, bool descending = false);
	bool doneLoading() const { return m_loader->progress().done(); }
	bool takeLoadNotice() { return m_loader->progress().take_notice(); }
	size_t loadedSongs() const { return m_loader->progress().songs().count(); }
	/// Keep a UI operation or a web query on a single view of the list.
	auto lockBrowser() const { return m_loader->progress().browser_guard(); }

  private:
	struct SongAccess;

	void filter_internal();

	rust::Box<browser::Browser> m_browser;
	Database& m_database;
	// Cancel and join the scan before releasing its browser and catalog.
	rust::Box<library::Loader> m_loader;
};
