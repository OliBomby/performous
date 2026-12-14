#include "songs.hh"
#include "configuration.hh"
#include "database.hh"
#include "unicode.hh"
#include "fs.hh"
#include "i18n.hh"
#include "performous-core/src/library.rs.h"
#include "rust/cxx.h"
#include "log.hh"
#include "platform.hh"
#include "profiler.hh"
#include "song.hh"

#include <fmt/format.h>
#include <unicode/stsearch.h>

#include <algorithm>
#include <cstddef>
#include <cstdlib>
#include <iostream>
#include <fstream>
#include <stdexcept>

Songs::Songs(Database& database, std::string const& songlist)
 : m_songlist(songlist), m_browser(browser::new_browser(config["songs/sort-order"].ui())), m_database(database) {
	m_updateTimer.setTarget(getInf());
	reload();
}

Songs::~Songs() {
	m_progress->cancel();
	if (m_thread.joinable()) m_thread.join();
}

void Songs::reload() {
	if (!m_progress->start()) return;
	if (m_thread.joinable()) m_thread.join();
	try {
		m_thread = std::thread([this] {
			try {
				reload_internal();
			} catch (std::exception const& e) {
				SpdLogger::error(LogSystem::SONGS, "Song loader error: {}", e.what());
			}
			m_progress->finish();
		});
	} catch (...) {
		m_progress->finish();
		throw;
	}
}

const std::string SONGS_CACHE_JSON_FILE = "songs.json";

void Songs::reload_internal() {
	{
		std::unique_lock<std::shared_mutex> l(m_mutex);
		m_store->clear();
	}
	SpdLogger::notice(LogSystem::SONGCACHE, "Reading song cache file...");
	Profiler prof("songloader");

	auto cache = loadCache();

	prof("load-cache");
	SpdLogger::notice(LogSystem::SONGCACHE, "Finished reading the song cache. Will now check songs on disk to update it if necessary.");

	Paths systemSongs = PathCache::getPathsConfig("paths/system-songs");
	Paths paths = PathCache::getPathsConfig("paths/songs");
	paths.insert(paths.begin(), systemSongs.begin(), systemSongs.end());

	for (auto it = paths.begin(); m_progress->running() && it != paths.end(); ++it) { //loop through stored directories from config
		std::string msg{fmt::format("Scanning directory={}.", *it)};
		try {
			if (!fs::is_directory(*it)) {
				SpdLogger::info(LogSystem::SONGS, "Not scanning directory={} (no such directory).", *it);
				continue;
			}
			size_t count = loadedSongs();
			reload_internal(*it, *cache);
			size_t diff = loadedSongs() - count;
			if (diff > 0 && m_progress->running()) {
				fmt::format_to(std::back_inserter(msg), "\n{}Loaded {} songs.", SpdLogger::newLineDec, diff);
				SpdLogger::info(LogSystem::SONGS, msg);
			}
		} catch (std::exception& e) {
			fmt::format_to(std::back_inserter(msg), "\n{}Error scanning folder. Exception={}", SpdLogger::newLineDec, e.what());
			SpdLogger::error(LogSystem::SONGS, msg);
		}
	}
	prof("build-list");

	// A cancelled scan must not replace the previous complete cache.
	if (!m_progress->running()) return;
	dumpSongs_internal();
	SpdLogger::notice(LogSystem::SONGS, "Done. Loaded {} songs.", loadedSongs());
	cache->save((PathCache::getCacheDir() / SONGS_CACHE_JSON_FILE).u8string(), *m_progress);
	SpdLogger::notice(LogSystem::SONGS, "Done updating cache.");
}

rust::Box<library::Refresh> Songs::loadCache() {
	const fs::path file = PathCache::getCacheDir() / SONGS_CACHE_JSON_FILE;
	try {
		auto data = library::read_cache(file.u8string());
		if (data.skipped) SpdLogger::warn(LogSystem::SONGCACHE, "Ignoring {} invalid entries in {}", data.skipped, file);
		auto cache = library::refresh(data.songs.size());
		for (auto& header: data.songs) {
			if (!m_progress->running()) break;
			cache->remember(std::move(header), std::rand());
		}
		return cache;
	} catch (rust::Error const& e) {
		SpdLogger::warn(LogSystem::SONGCACHE, "Cannot read {}. Rebuilding cache: {}", file, e.what());
		return library::refresh(0);
	}
}

void Songs::reload_internal(fs::path const& parent, library::Refresh& cache) {
	auto root = parent.u8string();
	auto scan = library::scan({reinterpret_cast<std::uint8_t const*>(root.data()), root.size()});
	while (m_progress->running()) {
		auto entry = scan->step();
		if (entry.event == library::Event::Done) return;
		if (entry.event == library::Event::Continue) continue;
		if (entry.event == library::Event::Error) {
			SpdLogger::error(LogSystem::SONGS, "Error accessing {}. Exception={}", parent, std::string(entry.message));
			continue;
		}
		try {
			auto p = fs::u8path(std::string(reinterpret_cast<char const*>(entry.path.data()), entry.path.size()));
			if (entry.event == library::Event::DepthLimit) {
				SpdLogger::info(LogSystem::SONGS, ">>> Not scanning for songs on {}, maximum depth reached (possibly due to cyclic symlinks.)", p);
				continue;
			}
			if (entry.event == library::Event::Ignored) {
				SpdLogger::debug(LogSystem::SONGS, "Ignoring metadata/backup file {}", p.filename().string());
				continue;
			}
			SongPtr song;
			std::unique_lock<std::mutex> duplicateLock;
			auto match = cache.lookup(std::move(entry.path));
			if (!match.empty()) {
				auto& cached = match[0];
				if (cached.header.mtime != 0 && cached.header.mtime == fs::last_write_time(p).time_since_epoch().count()) {
					// A repeated search path can reference an already published
					// song. Synchronize its metadata with the screen in that case.
					if (cached.live) duplicateLock = lockBrowser();
					else cached.live = std::make_shared<Song>(cached.header, cached.random_index);
					song = cached.live;
				} else {
					SpdLogger::info(LogSystem::SONGS, "Song={} has been modified on disk, re-reading.", p);
				}
			} else {
				SpdLogger::info(LogSystem::SONGS, "Found song={}, which was not present in the cache.", p);
			}
			if (!song) song = std::make_shared<Song>(p.parent_path(), p);

			// Capture the parsed header before the UI can start filling in notes,
			// preview timestamps or audio metadata on the live Song.
			try {
				cache.capture(song->cacheHeader());
			} catch (std::exception const& e) {
				SpdLogger::warn(LogSystem::SONGCACHE, "Skipping cache entry for {}: {}", p, e.what());
			}
			m_database.addSong(song);
			std::unique_lock lock(m_mutex);
			m_store->publish(std::move(song));
		} catch (SongParserException const& e) {
			SpdLogger::warn(LogSystem::SONGS, "{}", e);
		} catch (std::exception const& e) {
			SpdLogger::warn(LogSystem::SONGS, "Error loading song in {}: {}", parent, e.what());
		}
	}
}

void Songs::update() {
	bool changed;
	{
		std::shared_lock lock(m_mutex);
		changed = m_store->changed();
	}
	if (changed && m_updateTimer.get() > 0.5) filter_internal();
	if (m_firstUpdate) {
		m_firstUpdate = false;
		math_cover.reset();
		setToTarget(0);
	}
}

void Songs::setFilter(std::string const& val) {
	if (m_filter == val) return;
	m_filter = val;
	filter_internal();
}

void Songs::filter_internal() {
	m_updateTimer.setValue(0.0);
	View filtered;
	{
		std::unique_lock lock(m_mutex);
		filtered = m_store->read_changes();
	}
	if (!m_filter.empty() || typeNum() != 0) {
		try {
			auto filter = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(m_filter));
			icu::ErrorCode error;
			auto end = std::remove_if(filtered.begin(), filtered.end(), [&](library::Live const& item) {
				auto const& s = item.song;
				if (typeNum() && !m_browser->accepts({s->hasDance(), s->hasVocals(), s->hasDuet(),
					s->hasGuitars(), s->hasDrums(), s->hasKeyboard()})) return true;
				if (m_filter.empty()) return false;
				auto text = icu::UnicodeString::fromUTF8(s->strFull());
				icu::StringSearch search(filter, text, UnicodeUtil::m_searchCollator.get(), nullptr, error);
				return search.first(error) == USEARCH_DONE;
			});
			filtered.truncate(static_cast<std::size_t>(end - filtered.begin()));
		} catch (std::exception const&) {
			std::shared_lock lock(m_mutex);
			filtered = m_store->snapshot();
		}
	}
	arrange(filtered, true, false);
	m_view = std::move(filtered);
}

std::string Songs::typeDesc() const {
	switch (typeNum()) {
		case 0: return _("show all songs");
		case 1: return _("has dance");
		case 2: return _("has vocals");
		case 3: return _("has duet");
		case 4: return _("has guitar");
		case 5: return _("drums or keytar");
		case 6: return _("full band");
	}
	throw std::logic_error("Internal error: unknown type filter in Songs::typeDesc");
}

void Songs::typeChange(SortChange diff) {
	m_browser->change_kind(to_underlying(diff));
	filter_internal();
}

void Songs::typeCycle(unsigned short cat) {
	m_browser->cycle(cat);
	filter_internal();
}

std::string Songs::getSortDescription() const {
	using browser::Order;
	switch (m_browser->order()) {
		case Order::Random: return _("random order");
		case Order::Title: return _("sorted by song");
		case Order::Artist: return _("sorted by artist");
		case Order::Edition: return _("sorted by edition");
		case Order::Genre: return _("sorted by genre");
		case Order::Path: return _("sorted by path");
		case Order::Language: return _("sorted by language");
		case Order::Score: return _("sorted by score");
		case Order::MostSung: return _("sort by most sung");
		case Order::FileTime: return _("sort by file time");
		case Order::Creator: return _("sorted by creator");
	}
	throw std::logic_error("Internal error: unknown sort order in Songs::getSortDescription");
}

void Songs::sortChange(Game& game, SortChange diff) {
	m_browser->change_order(to_underlying(diff));
	config["songs/sort-order"].ui() = sortNum();
	arrange(m_view, false, false);
	writeConfig(game, false);
}

void Songs::sortSpecificChange(unsigned short sortOrder, bool descending) {
	m_browser->set_order(sortOrder);
	config["songs/sort-order"].ui() = sortNum();
	arrange(m_view, false, descending);
}

void Songs::arrange(View const& source, bool refresh, bool descending) {
	using browser::Order;
	auto order = m_browser->order();
	auto selected = currentPtr();
	std::string Song::* field = nullptr;
	switch (order) {
		case Order::Title: field = &Song::collateByTitle; break;
		case Order::Artist: field = &Song::collateByArtist; break;
		case Order::Edition: field = &Song::edition; break;
		case Order::Genre: field = &Song::genre; break;
		case Order::Language: field = &Song::language; break;
		case Order::Creator: field = &Song::creator; break;
		default: break;
	}
	if (field) {
		UnicodeUtil::m_sortCollator->setStrength(config["game/case-sorting"].b() ? icu::Collator::TERTIARY : icu::Collator::SECONDARY);
	}
	// Borrow keys only for the sort. Re-sorting starts in the previous order,
	// while a fresh filter starts in directory traversal order.
	std::vector<browser::Key> keys;
	keys.reserve(source.size());
	auto previous = m_browser->visible();
	for (std::size_t i = 0; i < source.size(); ++i) {
		auto index = refresh ? i : previous.at(i);
		auto const& song = source.at(index).song;
		browser::Key key{index, song == selected, song->randomIdx, {}};
		if (field) {
			auto const& text = (*song).*field;
			key.text = {reinterpret_cast<std::uint8_t const*>(text.data()), text.size()};
		} else if (order == Order::FileTime) {
			std::error_code ec;
			auto time = fs::last_write_time(song->path, ec);
			key.number = ec ? 0 : std::chrono::duration_cast<std::chrono::seconds>(time.time_since_epoch()).count();
			if (ec) SpdLogger::warn(LogSystem::SONGS, "Cannot read file time for {}, error={}", song->path, ec.message());
		} else if (order == Order::MostSung || order == Order::Score) {
			try {
				key.number = order == Order::Score ? m_database.getHiscore(song) : m_database.scoreCount(song);
			} catch (std::exception const&) {
				key.number = 0;
			}
		}
		keys.push_back(key);
	}
	if (order == Order::FileTime) {
		// Read timestamps together before waking the asynchronous logger.
		for (auto const& key: keys) {
			SpdLogger::debug(LogSystem::SONGS, "Song file={}, time since last write={}", source[key.index].song->path, key.number);
		}
	}
	if (order == Order::Path) {
		std::stable_sort(keys.begin(), keys.end(), [&](auto const& a, auto const& b) {
			return source[a.index].song->path < source[b.index].song->path;
		});
	}
	m_browser->arrange({keys.data(), keys.size()}, descending);
	syncTarget();
}

SongPtr Songs::currentPtr() const {
	return empty() ? nullptr : (*this)[m_browser->target()];
}

Song& Songs::current() {
	if (empty()) throw std::runtime_error("songs/error: out-of-bounds access attempt for Songs");
	return *(*this)[m_browser->target()];
}

Song const& Songs::current() const {
	if (empty()) throw std::runtime_error("songs/error: out-of-bounds access attempt for Songs");
	return *(*this)[m_browser->target()];
}

void Songs::dumpSongs_internal() {
	if (m_songlist.empty()) return;
	auto svec = [&] { std::shared_lock lock(m_mutex); return m_store->snapshot(); }();
	// The UI can replace the collator or update a song while the loader
	// exports. Keep the sort and file I/O outside the browser lock.
	std::vector<library::ExportSong> metadata;
	std::vector<std::pair<icu::UnicodeString, std::size_t>> keys;
	metadata.reserve(svec.size());
	keys.reserve(svec.size());
	auto lock = lockBrowser();
	std::unique_ptr<icu::Collator> collator(UnicodeUtil::m_sortCollator->clone());
	if (!collator) throw std::runtime_error("unicode/error: Cannot copy song list collator");
	for (auto const& item: svec) {
		auto const& song = item.song;
		auto cover = song->cover.u8string();
		library::ExportSong row{rust::String(song->collateByArtist), rust::String(song->collateByTitle),
			rust::String(song->artist), rust::String(song->title), {}};
		row.cover.reserve(cover.size());
		for (auto c: cover) row.cover.push_back(static_cast<std::uint8_t>(c));
		keys.emplace_back(icu::UnicodeString::fromUTF8(song->collateByArtist), metadata.size());
		metadata.push_back(std::move(row));
	}
	lock.unlock();
	std::sort(keys.begin(), keys.end(), [&](auto const& a, auto const& b) {
		icu::ErrorCode error;
		auto result = collator->compare(a.first, b.first, error);
		if (!error.isSuccess()) throw std::runtime_error("unicode/error: Sorting comparison error in CmpByField<std::string> ");
		return result == UCOL_LESS;
	});
	std::vector<library::ExportSong> rows;
	rows.reserve(keys.size());
	for (auto const& key: keys) rows.push_back(std::move(metadata[key.second]));
	auto errors = library::export_songs({reinterpret_cast<std::uint8_t const*>(m_songlist.data()), m_songlist.size()},
		{rows.data(), rows.size()});
	for (auto const& error: errors) {
		auto guard = lockBrowser();
		auto const& song = *svec.at(keys.at(error.index).second).song;
		SpdLogger::error(LogSystem::SONGS, "Error setting cover image for song={}({}). Exception={}",
			song.str(), song.path, std::string(error.message));
	}
}

void Songs::syncTarget() {
	math_cover.setTarget(currentId(), static_cast<std::ptrdiff_t>(size()));
}

void Songs::setToTarget(int target) {
	m_browser->navigate(target, false);
	syncTarget();
}

void Songs::advance(int diff) {
	m_browser->navigate(diff, true);
	syncTarget();
}
