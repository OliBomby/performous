#include "songs.hh"
#include "configuration.hh"
#include "database.hh"
#include "unicode.hh"
#include "fs.hh"
#include "i18n.hh"
#include "json.hh"
#include "libxml++.hh"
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
#include <regex>
#include <stdexcept>

namespace {
	/// File of a music track, or "" if the song has none. Unlike music[name], never inserts into the map:
	/// this runs on the loader thread while the UI may be using the same Song.
	std::string musicFile(Song const& song, std::string const& track) {
		auto it = song.music.find(track);
		return it == song.music.end() ? std::string() : it->second.string();
	}

}

Songs::Songs(Database& database, std::string const& songlist)
 : m_songlist(songlist), m_browser(browser::new_browser(config["songs/sort-order"].ui())), m_database(database) {
	m_updateTimer.setTarget(getInf());
	reload();
}

Songs::~Songs() {
	m_loading = false; // Terminate song loading if currently in progress
	m_thread->join();
}

void Songs::reload() {
	if (m_loading) return;
	if (doneLoading == true) {
		doneLoading = false;
		displayedAlert = false;
	}
	// Run loading thread
	m_loading = true;
	if (m_thread) m_thread->join();
	m_thread = std::make_unique<std::thread>([this]{ reload_internal(); });
}

const std::string SONGS_CACHE_JSON_FILE = "songs.json";

void Songs::reload_internal() {
	{
		std::unique_lock<std::shared_mutex> l(m_mutex);
		m_songs.clear();
		m_dirty = true;
	}
	SpdLogger::notice(LogSystem::SONGCACHE, "Reading song cache file...");
	Profiler prof("songloader");

	auto cache = loadCache();

    prof("load-cache");
	SpdLogger::notice(LogSystem::SONGCACHE, "Finished reading the song cache. Will now check songs on disk to update it if necessary.");

	Paths systemSongs = PathCache::getPathsConfig("paths/system-songs");
	Paths paths = PathCache::getPathsConfig("paths/songs");
	paths.insert(paths.begin(), systemSongs.begin(), systemSongs.end());

	for (auto it = paths.begin(); m_loading && it != paths.end(); ++it) { //loop through stored directories from config
		std::string msg{fmt::format("Scanning directory={}.", *it)};
		try {
			if (!fs::is_directory(*it)) {
				SpdLogger::info(LogSystem::SONGS, "Not scanning directory={} (no such directory).", *it);
				continue;
			}
			size_t count = loadedSongs();
			reload_internal(*it, cache);
			size_t diff = loadedSongs() - count;
			if (diff > 0 && m_loading) {
				fmt::format_to(std::back_inserter(msg), "\n{}Loaded {} songs.", SpdLogger::newLineDec, diff);
				SpdLogger::info(LogSystem::SONGS, msg);
			}
		} catch (std::exception& e) {
			fmt::format_to(std::back_inserter(msg), "\n{}Error scanning folder. Exception={}", SpdLogger::newLineDec, e.what());
			SpdLogger::error(LogSystem::SONGS, msg);
		}
	}
	prof("build-list");

	if (m_loading) dumpSongs_internal(); // Dump the songlist to file (if requested)
	m_loading = false;
	SpdLogger::notice(LogSystem::SONGS, "Done. Loaded {} songs.", loadedSongs());
	CacheSonglist();
	SpdLogger::notice(LogSystem::SONGS, "Done updating cache.");
	doneLoading = true;
}

Songs::Cache Songs::loadCache() {
	const fs::path songsMetaFile = PathCache::getCacheDir() / SONGS_CACHE_JSON_FILE;
	auto jsonRoot = readJSON(songsMetaFile);
	Cache cache;
	for (auto const& songData : jsonRoot) {
		auto song = std::make_shared<Song>(songData);
		cache[song->filename.string()] = std::move(song);
	}
	return cache;
}

void Songs::CacheSonglist() {
	auto jsonRoot = nlohmann::json::array();
	std::shared_lock<std::shared_mutex> l(m_mutex);
	for (auto const& song : m_songs) {
		auto songObject = nlohmann::json::object();
		if(!song->path.string().empty()) {
			songObject["txtFileFolder"] = song->path.string();
		}
		if(!song->filename.string().empty()) {
			songObject["txtFile"] = song->filename.string();
		}
		if(!song->title.empty()) {
			songObject["title"] = song->title;
		}
		if(!song->artist.empty()) {
			songObject["artist"] = song->artist;
		}
		if(!song->edition.empty()) {
			songObject["edition"] = song->edition;
		}
		if (!song->tags.empty()) {
			songObject["tags"] = song->tags;
		}
		if (!song->version.empty()) {
			songObject["version"] = song->version;
		}
		if (song->year != 0) {
			songObject["year"] = song->year;
		}
		if(!song->language.empty()) {
			songObject["language"] = song->language;
		}
		if(!song->creator.empty()) {
			songObject["creator"] = song->creator;
		}
		if (!song->providedBy.empty()) {
			songObject["providedBy"] = song->providedBy;
		}
		if (!song->comment.empty()) {
			songObject["comment"] = song->comment;
		}
		if(!song->genre.empty()) {
			songObject["genre"] = song->genre;
		}
		if(!song->cover.string().empty()) {
			songObject["cover"] = song->cover.string();
		}
		if(!song->background.string().empty()) {
			songObject["background"] = song->background.string();
		}
		if(!musicFile(*song, TrackName::BGMUSIC).empty()) {
			songObject["songFile"] = musicFile(*song, TrackName::BGMUSIC);
		}
		if (!musicFile(*song, TrackName::INSTRUMENTAL).empty()) {
			songObject["instrumental"] = musicFile(*song, TrackName::INSTRUMENTAL);
		}
		if(!song->midifilename.string().empty()) {
			songObject["midiFile"] = song->midifilename.string();
		}
		if(!song->video.string().empty()) {
			songObject["videoFile"] = song->video.string();
		}
		if(!std::isnan(song->start)) {
			songObject["start"] = song->start;
		}
		if (!std::isnan(song->end)) {
			songObject["end"] = song->end;
		}
		if(!std::isnan(song->videoGap)) {
			songObject["videoGap"] = song->videoGap;
		}
		if(!std::isnan(song->preview_start)) {
			songObject["previewStart"] = song->preview_start;
		}
		if(!musicFile(*song, TrackName::INSTRUMENTAL).empty()) {
			songObject["instrumental"] = musicFile(*song, TrackName::INSTRUMENTAL);
		}
		if(!musicFile(*song, TrackName::VOCAL_LEAD).empty()) {
			songObject["vocals"] = musicFile(*song, TrackName::VOCAL_LEAD);
		}
		if(!musicFile(*song, TrackName::VOCAL_BACKING).empty()) {
			songObject["vocalsBacking"] = musicFile(*song, TrackName::VOCAL_BACKING);
		}
		if(!musicFile(*song, TrackName::PREVIEW).empty()) {
			songObject["preview"] = musicFile(*song, TrackName::PREVIEW);
		}
		if(!musicFile(*song, TrackName::GUITAR).empty()) {
			songObject["guitar"] = musicFile(*song, TrackName::GUITAR);
		}
		if(!musicFile(*song, TrackName::BASS).empty()) {
			songObject["bass"] = musicFile(*song, TrackName::BASS);
		}
		if(!musicFile(*song, TrackName::DRUMS).empty()) {
			songObject["drums"] = musicFile(*song, TrackName::DRUMS);
		}
		if(!musicFile(*song, TrackName::DRUMS_SNARE).empty()) {
			songObject["drumsSnare"] = musicFile(*song, TrackName::DRUMS_SNARE);
		}
		if(!musicFile(*song, TrackName::DRUMS_CYMBALS).empty()) {
			songObject["drumsCymbals"] = musicFile(*song, TrackName::DRUMS_CYMBALS);
		}
		if(!musicFile(*song, TrackName::DRUMS_TOMS).empty()) {
			songObject["drumsToms"] = musicFile(*song, TrackName::DRUMS_TOMS);
		}
		if(!musicFile(*song, TrackName::KEYBOARD).empty()) {
			songObject["keyboard"] = musicFile(*song, TrackName::KEYBOARD);
		}
		if(!musicFile(*song, TrackName::GUITAR_COOP).empty()) {
			songObject["guitarCoop"] = musicFile(*song, TrackName::GUITAR_COOP);
		}
		if(!musicFile(*song, TrackName::GUITAR_RHYTHM).empty()) {
			songObject["guitarRhythm"] = musicFile(*song, TrackName::GUITAR_RHYTHM);
		}

		if (!song->m_bpms.empty()) {
			songObject["bpm"] = 15 / song->m_bpms.front().step;
		}

		// Cache songtype also.
		if(song->hasVocals()) {
			songObject["vocalTracks"] = song->vocalTracks.size();
		}
		songObject["keyboardTracks"] = song->hasKeyboard();
		songObject["drumTracks"] = song->hasDrums();
		songObject["danceTracks"] = song->hasDance();
		songObject["guitarTracks"] = song->hasGuitars();

		// do not store loadStatus as FULL, as that is only true after it has been fully parsed
		// a song loaded from cache only ever has the header information at best and should not be considered
		// fully parsed
		songObject["loadStatus"] = std::min(song->loadStatus, Song::LoadStatus::HEADER);

		// Collate info
		songObject["collateByTitle"] = song->collateByTitle;
		songObject["collateByTitleOnly"] = song->collateByTitleOnly;
		songObject["collateByArtist"] = song->collateByArtist;
		songObject["collateByArtistOnly"] = song->collateByArtistOnly;

		songObject["mtime"] = song->mtime;  // last modified time, for cache invalidation

		if(songObject != nlohmann::json::object()) {
			jsonRoot.emplace_back(std::move(songObject));
		}
	}

	fs::path cacheDir = PathCache::getCacheDir() / SONGS_CACHE_JSON_FILE;
	writeJSON(jsonRoot, cacheDir);
	}

void Songs::reload_internal(fs::path const& parent, Cache const& cache) {
	try {
		std::regex expression(R"((\.txt|^song\.ini|^notes\.xml|\.sm)$)", std::regex_constants::icase);
		if (fs::is_empty(parent)) {
			SpdLogger::notice(LogSystem::SONGS, "Empty directory={}, skipping from song search.", parent);
			return;
		}
		auto iterator = fs::recursive_directory_iterator(parent, fs::directory_options::follow_directory_symlink);
		auto maxDepth = iterator.depth() + 10;
		for (; iterator != fs::recursive_directory_iterator(); ++iterator) { //loop through files
			auto const& dir = *iterator;
			if (!m_loading) return; // early return in case scanning is long and user wants to exit quickly
			if (dir.is_directory()) {
				// Don't descend any deeper: skipping only the files would still walk cyclic symlinks forever
				if (iterator.depth() >= maxDepth) {
					SpdLogger::info(LogSystem::SONGS, ">>> Not scanning for songs on {}, maximum depth reached (possibly due to cyclic symlinks.)", dir.path());
					iterator.disable_recursion_pending();
				}
				continue;
			}
			fs::path p = dir.path();
			if (!regex_search(p.filename().string(), expression)) {
				continue; //if the folder does not contain any of the requested files, ignore it
			}
			std::regex ignoredFiles("^(\\._.*|\\.\\#.*)$");  // skip MacOS meta, common backup files
			if ( regex_search(p.filename().string(), ignoredFiles)) {
				SpdLogger::debug(LogSystem::SONGS, "Ignoring metadata/backup file {}", p.filename().string());
				continue; // skip trying to load these files (which causes an exception log)
			}
			try { //found song file, make a new song with it.
				auto song = std::shared_ptr<Song>{};
				auto match = cache.find(p.string());
				if ( match != cache.end()) {
					// Check if the file has been modified since it was cached
					auto currentMtime = fs::last_write_time(p).time_since_epoch().count();
					if (match->second->mtime != 0 && match->second->mtime == currentMtime) {
						song = match->second;
					}
					else {
						SpdLogger::info(LogSystem::SONGS, "Song={} has been modified on disk, re-reading.", p);
						song = std::make_shared<Song>(p.parent_path(), p);
					}
				}
				else {
					SpdLogger::info(LogSystem::SONGS, "Found song={}, which was not present in the cache.", p);
					song = std::make_shared<Song>(p.parent_path(), p);
				}
				std::unique_lock<std::shared_mutex> l(m_mutex);
				m_songs.emplace_back(song); //put it in the database, if found twice will appear in double
				m_database.addSong(song);
				m_dirty = true;
			} catch (SongParserException const& e) {
				SpdLogger::warn(LogSystem::SONGS, "{}", e);
			}
		}
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::SONGS, "Error accessing {}. Exception={}", parent, e.what());
	}
}

void Songs::update() {
	if (m_dirty && m_updateTimer.get() > 0.5) filter_internal();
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
	SongCollection filtered;
	{
		std::shared_lock lock(m_mutex);
		m_dirty = false;
		filtered = m_songs;
	}
	if (!m_filter.empty() || typeNum() != 0) {
		try {
			auto filter = icu::UnicodeString::fromUTF8(UnicodeUtil::convertToUTF8(m_filter));
			icu::ErrorCode error;
			auto end = std::remove_if(filtered.begin(), filtered.end(), [&](SongPtr const& s) {
				if (typeNum() && !m_browser->accepts({s->hasDance(), s->hasVocals(), s->hasDuet(),
					s->hasGuitars(), s->hasDrums(), s->hasKeyboard()})) return true;
				if (m_filter.empty()) return false;
				auto text = icu::UnicodeString::fromUTF8(s->strFull());
				icu::StringSearch search(filter, text, UnicodeUtil::m_searchCollator.get(), nullptr, error);
				return search.first(error) == USEARCH_DONE;
			});
			filtered.erase(end, filtered.end());
		} catch (std::exception const&) {
			std::shared_lock lock(m_mutex);
			filtered = m_songs;
		}
	}
	arrange(filtered, true, false);
	m_view.swap(filtered);
}

namespace {

	/// A functor that compares songs based on a selected member field of them.
	template<typename Field> class CmpByField {
		Field Song::* m_field;
		bool m_ascending;
	  public:
		/** @param field a pointer to the field to use (pointer to member) **/
		CmpByField(Field Song::* field, bool ascending): m_field(field), m_ascending(ascending) {}
		/// Compare left < right
		bool operator()(Song const& left , Song const& right) {
			return left.*m_field < right.*m_field;
		}
		/// Compare *left < *right
		bool operator()(std::shared_ptr<Song> const& left, std::shared_ptr<Song> const& right) {
			return operator()(*left, *right);
		}
	};

	template<> class CmpByField<std::string> {
		std::string Song::* m_field;
		bool m_ascending;
	  public:
		/** @param field a pointer to the field to use (pointer to member) **/
		CmpByField(std::string Song::* field, bool ascending): m_field(field), m_ascending(ascending) {}
		/// Compare left < right
		bool operator()(Song const& left , Song const& right) {
			icu::UnicodeString leftVal = icu::UnicodeString::fromUTF8(left.*m_field);
			icu::UnicodeString rightVal = icu::UnicodeString::fromUTF8(right.*m_field);
			icu::ErrorCode sortError;
			UCollationResult result = UnicodeUtil::m_sortCollator->compare(leftVal, rightVal, sortError);
			if (sortError.isSuccess()) {
				return result == UCOL_LESS ? m_ascending : !m_ascending;
			}
			else {
				throw std::runtime_error("unicode/error: Sorting comparison error in CmpByField<std::string> ");
			}
		}
		/// Compare *left < *right
		bool operator()(std::shared_ptr<Song> const& left, std::shared_ptr<Song> const& right) {
			return operator()(*left, *right);
		}
	};

	/// A helper for easily constructing CmpByField objects
	template <typename T> CmpByField<T> customComparator(T Song::*field, bool ascending) { return CmpByField<T>(field, ascending); }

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

void Songs::arrange(SongCollection const& source, bool refresh, bool descending) {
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
		auto const& song = source.at(index);
		browser::Key key{index, song == selected, song->randomIdx, {}};
		if (field) {
			auto const& text = (*song).*field;
			key.text = {reinterpret_cast<std::uint8_t const*>(text.data()), text.size()};
		} else if (order == Order::FileTime) {
			std::error_code ec;
			auto time = fs::last_write_time(song->path, ec);
			key.number = ec ? 0 : std::chrono::duration_cast<std::chrono::seconds>(time.time_since_epoch()).count();
			if (ec) SpdLogger::warn(LogSystem::SONGS, "Cannot read file time for {}, error={}", song->path, ec.message());
			else SpdLogger::debug(LogSystem::SONGS, "Song file={}, time since last write={}", song->path, key.number);
		} else if (order == Order::MostSung || order == Order::Score) {
			try {
				key.number = order == Order::Score ? m_database.getHiscore(song) : m_database.scoreCount(song);
			} catch (std::exception const&) {
				key.number = 0;
			}
		}
		keys.push_back(key);
	}
	if (order == Order::Path) {
		std::stable_sort(keys.begin(), keys.end(), [&](auto const& a, auto const& b) {
			return source[a.index]->path < source[b.index]->path;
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

namespace {
	void dumpCover(xmlpp::Element* song, Song const& s, size_t num) {
		try {
			std::string ext = s.cover.extension().string();
			if (exists(s.cover)) {
				std::string coverlink = fmt::format("covers/{:04d}{:1}", num, ".jpg");
				if (fs::is_symlink(coverlink)) fs::remove(coverlink);
				create_symlink(s.cover, coverlink);
				xmlpp::set_first_child_text(xmlpp::add_child_element(song, "cover"), coverlink);
			}
		} catch (std::exception& e) {
			SpdLogger::error(LogSystem::SONGS, "Error setting cover image for song={}({}). Exception={}", s.str(), s.path, e.what());
		}
	}

	template<typename SongCollection>
	void dumpXML(SongCollection const& svec, std::string const& filename) {
		xmlpp::Document doc;
		xmlpp::Element* songlist = doc.create_root_node("songlist");
		songlist->set_attribute("size", std::to_string(svec.size()));
		for (size_t i = 0; i < svec.size(); ++i) {
			Song const& s = *svec[i];
			xmlpp::Element* song = xmlpp::add_child_element(songlist, "song");
			song->set_attribute("num", std::to_string(i + 1));
			xmlpp::Element* collate = xmlpp::add_child_element(song, "collate");
			xmlpp::set_first_child_text(xmlpp::add_child_element(collate, "artist"), s.collateByArtist);
			xmlpp::set_first_child_text(xmlpp::add_child_element(collate, "title"), s.collateByTitle);
			xmlpp::set_first_child_text(xmlpp::add_child_element(song, "artist"), s.artist);
			xmlpp::set_first_child_text(xmlpp::add_child_element(song, "title"), s.title);
			if (!s.cover.empty()) dumpCover(song, s, i + 1);
		}
		doc.write_to_file_formatted(filename, "UTF-8");
	}
}

void Songs::dumpSongs_internal() const {
	if (m_songlist.empty()) return;
	SongCollection svec = [&] { std::shared_lock<std::shared_mutex> l(m_mutex); return m_songs; }();
	std::sort(svec.begin(), svec.end(), customComparator(&Song::collateByArtist, true));
	fs::path coverpath = fs::path(m_songlist) / "covers";
	fs::create_directories(coverpath);
	dumpXML(svec, m_songlist + "/songlist.xml");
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
