#include "songs.hh"
#include "assets.hh"
#include "configuration.hh"
#include "database.hh"
#include "unicode.hh"
#include "fs.hh"
#include "performous-core/src/library.rs.h"
#include "rust/cxx.h"
#include "log.hh"
#include "platform.hh"
#include "song.hh"

#include <fmt/format.h>
#include <unicode/stsearch.h>

#include <algorithm>
#include <cstddef>
#include <stdexcept>

Songs::Songs(Database& database, std::string const& songlist)
 : m_songlist(songlist), m_browser(browser::new_browser(config["songs/sort-order"].ui())), m_database(database) {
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
		// Copy the lists on the UI thread. The path picker can edit them
		// while this scan is reading the cache or walking a previous root.
		m_thread = std::thread([this, system = config["paths/system-songs"].sl(), user = config["paths/songs"].sl()] {
			try {
				reload_internal(system, user);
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

struct Songs::FolderVisitor final : library::Visitor {
	Songs& songs;
	explicit FolderVisitor(Songs& owner) : songs(owner) {}

	rust::Vec<std::uint8_t> display_path(rust::Slice<std::uint8_t const> path) const override {
		auto name = formatPath(assets::path(path));
		rust::Vec<std::uint8_t> bytes;
		bytes.reserve(name.size());
		for (auto c: name) bytes.push_back(static_cast<std::uint8_t>(c));
		return bytes;
	}

	void export_list() override { songs.dumpSongs_internal(); }

	bool unchanged(rust::Slice<std::uint8_t const> path, std::int64_t mtime) const override {
		// Preserve the platform-specific file clock used in existing caches.
		return fs::last_write_time(assets::path(path)).time_since_epoch().count() == mtime;
	}

	bool publish_file(rust::Slice<std::uint8_t const> path, rust::Slice<library::Cached> match, rust::Vec<library::Header>& headers) override {
		try {
			auto p = assets::path(path);
			SongPtr song;
			std::unique_lock<std::mutex> duplicateLock;
			if (!match.empty()) {
				auto& cached = match[0];
				// A repeated root may share a song already used by the browser.
				if (cached.live) duplicateLock = songs.lockBrowser();
				else cached.live = std::make_shared<Song>(cached.header, cached.random_index);
				song = cached.live;
			}
			if (!song) song = std::make_shared<Song>(p.parent_path(), p);

			// Capture the parsed header before the UI can start filling in notes,
			// preview timestamps or audio metadata on the live Song.
			try {
				headers.push_back(song->chart.cache_header());
			} catch (std::exception const& e) {
				SpdLogger::warn(LogSystem::SONGCACHE, "Skipping cache entry for {}: {}", p, e.what());
			}
			songs.m_database.addSong(song);
			std::unique_lock lock(songs.m_mutex);
			songs.m_store->publish(std::move(song));
			return true;
		} catch (SongParserException const& e) {
			SpdLogger::warn(LogSystem::SONGS, "{}", e);
		}
		return false;
	}
};

void Songs::reload_internal(std::vector<std::string> const& system, std::vector<std::string> const& user) {
	{
		std::unique_lock<std::shared_mutex> l(m_mutex);
		m_store->clear();
	}
	auto paths = assets::songFolders(system, user);
	auto cache = (PathCache::getCacheDir() / "songs.json").u8string();
	FolderVisitor visitor(*this);
	m_progress->reload(assets::bytes(cache), {paths.data(), paths.size()}, visitor);
}

void Songs::setFilter(rust::Str query) {
	if (m_browser->set_filter(query)) filter_internal();
}

struct Songs::SongAccess final : browser::SongAccess {
	explicit SongAccess(Songs& collection) : songs(collection) {}
	Songs& songs;
	icu::UnicodeString term;
	icu::ErrorCode error;

	void store_order(std::uint16_t order) override { config["songs/sort-order"].ui() = order; }
	void reload() override { songs.reload(); }

	bool changed() const override {
		std::shared_lock lock(songs.m_mutex);
		return songs.m_store->changed();
	}

	rust::Vec<library::Live> snapshot(bool consume) override {
		if (consume) {
			std::unique_lock lock(songs.m_mutex);
			return songs.m_store->read_changes();
		}
		std::shared_lock lock(songs.m_mutex);
		return songs.m_store->snapshot();
	}

	void prepare_filter(rust::Str query) override {
		term = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(std::string(query)));
	}

	library::Chart const& metadata(Song const& song) const noexcept override { return song.chart; }

	bool matches(Song const& song) override {
		auto bytes = song.chart.info.search_text(assets::bytes(formatPath(song.folder())));
		auto text = icu::UnicodeString::fromUTF8({reinterpret_cast<char const*>(bytes.data()), static_cast<int32_t>(bytes.size())});
		icu::StringSearch search(term, text, UnicodeUtil::m_searchCollator.get(), nullptr, error);
		return search.first(error) != USEARCH_DONE;
	}

	void set_strength() const override {
		UnicodeUtil::m_sortCollator->setStrength(config["game/case-sorting"].b() ? icu::Collator::TERTIARY : icu::Collator::SECONDARY);
	}

	std::int64_t number(library::Live const& row, browser::Order mode) const override {
		auto const& song = row.song;
		if (!song) return 0;
		if (mode == browser::Order::Score) return songs.m_database.getHiscore(song);
		if (mode == browser::Order::MostSung) return static_cast<std::int64_t>(songs.m_database.scoreCount(song));
		std::error_code ec;
		auto time = fs::last_write_time(song->folder(), ec);
		if (ec) SpdLogger::warn(LogSystem::SONGS, "Cannot read file time for {}, error={}", song->folder(), ec.message());
		return ec ? 0 : std::chrono::duration_cast<std::chrono::seconds>(time.time_since_epoch()).count();
	}

	void log_times(rust::Slice<library::Live const> rows, rust::Slice<browser::Key const> keys) const override {
		auto names = assets::log_paths(assets::bytes(PathCache::getBaseDir().u8string()));
		for (auto const& key: keys) {
			auto const& song = rows.at(key.index).song;
			if (!song) continue;
			auto label = names->folder({song->chart.folder.data(), song->chart.folder.size()});
			auto name = label.bytes.empty() ? formatPath(song->folder()) : assets::path(label).string();
			SpdLogger::debug(LogSystem::SONGS, "Song file={}, time since last write={}", name, key.number);
		}
	}

#ifdef _WIN32
	std::int32_t compare_paths(library::Live const& a, library::Live const& b) const noexcept override {
		if (!a.song || !b.song) return int(bool(a.song)) - int(bool(b.song));
		return a.song->folder().compare(b.song->folder());
	}
#endif
};

void Songs::update() {
	SongAccess access(*this);
	m_browser->update(access);
}

browser::PreviewChange Songs::preview(browser::Screen& picker, playback::Output const& output) {
	SongAccess access(*this);
	return m_browser->preview(picker, access, output);
}

void Songs::filter_internal() {
	SongAccess access(*this);
	m_browser->refresh(access);
}

void Songs::typeChange(SortChange diff) {
	m_browser->change_kind(to_underlying(diff));
	filter_internal();
}

browser::Command Songs::control(browser::Screen& picker, input::Action const& event, bool playlistEmpty) {
	SongAccess access(*this);
	return m_browser->control(picker, access, event.button, event.menu, playlistEmpty);
}

bool Songs::keyInput(browser::Screen& picker, desktop::ScreenInput const& event) {
	SongAccess access(*this);
	return m_browser->key_input(picker, access, event);
}

void Songs::sortSpecificChange(unsigned short sortOrder, bool descending) {
	SongAccess access(*this);
	m_browser->sort_specific(access, sortOrder, descending);
}

SongPtr Songs::currentPtr() const {
	return m_browser->selected();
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
		auto row = song->chart.export_row();
		auto artist = icu::StringPiece(row.artist_key.data(), static_cast<std::int32_t>(row.artist_key.size()));
		keys.emplace_back(icu::UnicodeString::fromUTF8(artist), metadata.size());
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
			song.str(), song.folder(), std::string(error.message));
	}
}

void Songs::setToTarget(int target) {
	m_browser->navigate(target, false);
}
