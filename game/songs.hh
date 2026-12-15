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
	void preview(browser::Screen& picker, browser::Controls& host, playback::Output const& output, browser::BrowserArt& art);
	/// reloads songlist
	void reload();
	/// array access
	SongPtr const& operator[](std::size_t pos) const { return view().rows().at(view().visible().at(pos)).song; }
	/// number of songs
	size_t size() const { return view().visible().size(); }
	/// true if empty
	bool empty() const { return view().visible().empty(); }
	void control(browser::Screen& picker, input::Action const& event, browser::Controls& host, playback::Output const& output);
	bool keyInput(browser::Screen& picker, desktop::ScreenInput const& event);
	browser::Browser const& view() const { return *m_collection.view; }
	/// Match the query with the active ICU collator.
	void setFilter(rust::Str query);
	enum class SortChange : int { BACK = -1, RESET = 0, FORWARD = 1 };
	void typeChange(SortChange diff);
	bool doneLoading() const { return progress().done(); }
	void sortSpecificChange(unsigned short sortOrder, bool descending = false);
	library::Progress const& progress() const { return m_collection.loader->progress(); }
	/// Keep a UI operation or a web query on a single view of the list.
	auto lockBrowser() const { return progress().browser_guard(); }

  private:
	struct SongAccess;

	browser::Collection m_collection;
	Database& m_database;
};
