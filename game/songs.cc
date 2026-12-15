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

#include <algorithm>
#include <fmt/format.h>
#include <unicode/stsearch.h>

#include <algorithm>
#include <cstddef>
#include <stdexcept>

Songs::Songs(Database& database, std::string const& songlist)
 : m_browser(browser::new_browser(config["songs/sort-order"].ui())), m_database(database),
   m_loader(library::loader(database.songIndex(), assets::bytes(songlist))) {
	reload();
}

void Songs::reload() {
	auto const& system = stringList(config["paths/system-songs"]).text;
	auto const& user = stringList(config["paths/songs"]).text;
	m_loader->reload({system.data(), system.size()}, {user.data(), user.size()});
}

void Songs::setFilter(rust::Str query) {
	if (m_browser->set_filter(query)) filter_internal();
}

struct Songs::SongAccess final : browser::SongAccess {
	explicit SongAccess(Songs& collection) : songs(collection) {}
	Songs& songs;
	icu::UnicodeString term;
	icu::ErrorCode error;

	void store_order(std::uint16_t order) override { config["songs/sort-order"].set_count(order); }
	void reload() override { songs.reload(); }

	library::Store const& library_store() const noexcept override { return songs.m_loader->progress().songs(); }

	void prepare_filter(rust::Str query) override {
		term = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(std::string(query)));
	}


	bool matches(Song const& song) override {
		auto bytes = song.info.search_text(assets::bytes(formatPath(songFolder(song))));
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
		auto time = fs::last_write_time(songFolder(*song), ec);
		if (ec) SpdLogger::warn(LogSystem::SONGS, "Cannot read file time for {}, error={}", songFolder(*song), ec.message());
		return ec ? 0 : std::chrono::duration_cast<std::chrono::seconds>(time.time_since_epoch()).count();
	}

	void log_times(rust::Slice<library::Live const> rows, rust::Slice<browser::Key const> keys) const override {
		auto names = assets::log_paths(assets::bytes(PathCache::getBaseDir().u8string()));
		for (auto const& key: keys) {
			auto const& song = rows.at(key.index).song;
			if (!song) continue;
			auto label = names->folder({song->folder.data(), song->folder.size()});
			auto name = label.bytes.empty() ? formatPath(songFolder(*song)) : assets::path(label).string();
			SpdLogger::debug(LogSystem::SONGS, "Song file={}, time since last write={}", name, key.number);
		}
	}

#ifdef _WIN32
	void sort_paths(rust::Slice<library::Live const> rows, rust::Slice<browser::Key> keys) const override {
		// Native drive and separator comparisons, with a single UTF-16
		// conversion per row and no cross-language calls during sorting.
		if (keys.size() < 2) return;
		std::vector<fs::path> paths;
		paths.reserve(rows.size());
		for (auto const& row: rows) paths.push_back(row.song ? songFolder(*row.song) : fs::path{});
		std::stable_sort(keys.data(), keys.data() + keys.size(), [&](auto const& a, auto const& b) {
			auto const& left = rows.at(a.index).song;
			auto const& right = rows.at(b.index).song;
			if (!left || !right) return !left && right;
			return paths[a.index].compare(paths[b.index]) < 0;
		});
	}
#endif
};

void Songs::update() {
	SongAccess access(*this);
	m_browser->update(access);
}

void Songs::preview(browser::Screen& picker, browser::Controls& host, playback::Output const& output) {
	SongAccess access(*this);
	m_browser->update_player(picker, access, host, output);
}

void Songs::filter_internal() {
	SongAccess access(*this);
	m_browser->refresh(access);
}

void Songs::typeChange(SortChange diff) {
	m_browser->change_kind(to_underlying(diff));
	filter_internal();
}

void Songs::control(browser::Screen& picker, input::Action const& event, browser::Controls& host, playback::Output const& output) {
	SongAccess access(*this);
	m_browser->dispatch(picker, access, host, output, event.button, event.menu);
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

void Songs::setToTarget(int target) {
	m_browser->navigate(target, false);
}
