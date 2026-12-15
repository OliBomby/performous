#include "game/assets.hh"
#include "game/configuration.hh"
#include "game/songitems.hh"
#include "game/unicode.hh"
#include "performous-core/src/game.rs.h"
#include "performous-core/src/browser.rs.h"
#include "performous-core/src/library.rs.h"
#include <algorithm>
#include <gtest/gtest.h>

namespace {
	class SongCatalog: public testing::Test {
		Config original;
	protected:
		void SetUp() override {
			original.swap(config);
			auto& terms = config["game/sorting_ignore"];
			terms = settings::blank_item("string_list");
			terms.value.append(assets::bytes("The"));
		}
		void TearDown() override { original.swap(config); }

		SongPtr example() {
			auto song = std::make_shared<Song>();
			song->chart.info.artist = "The Band";
			song->chart.info.title = "Title";
			song->chart.collate(assets::bytes("Band,The"), assets::bytes("Title"), {});
			return song;
		}
	};
}

TEST_F(SongCatalog, DuplicateIdsAndMatchingOrder) {
	SongItems items;
	EXPECT_EQ(items.addSongItem("The Band", "TITLE", false, 9), 9u);
	EXPECT_EQ(items.addSongItem("Band,the", "Title", false, 2), 2u);
	EXPECT_EQ(items.addSongItem("Other", "Track", false, 9), 10u);
	EXPECT_EQ(items.addSongItem("Third", "Track"), 11u);
	EXPECT_EQ(items.lookup(example()), 2u);
	EXPECT_EQ(items.lookup(9u), "Band,The - TITLE");
	EXPECT_FALSE(items.lookup(0u));
	EXPECT_FALSE(items.getSong(2u));
}

TEST_F(SongCatalog, LiveSongAndBrokenStateSurviveRescan) {
	SongItems items;
	auto first = example();
	items.addSong(first);
	EXPECT_EQ(items.getSongId(first), 0u);
	items.setBroken(first, true);
	EXPECT_TRUE(first->chart.broken);
	auto second = example();
	items.addSong(second);
	EXPECT_EQ(items.size(), 1u);
	EXPECT_EQ(items.getSong(0), second);
	EXPECT_TRUE(second->chart.broken);
	EXPECT_THROW(items.getSongId(first), std::logic_error);
	EXPECT_EQ(items.lookup(0u), "The Band - Title");
}

TEST_F(SongCatalog, SavedOrderAndLiveFlag) {
	SongItems items;
	items.addSongItem("Other", "Title", false, 14);
	items.addSongItem("The Band", "Title", false, 7);
	auto song = example();
	items.addSong(song);
	items.setBroken(song, true);
	saved::Records records;
	items.save(records);
	auto decoded = saved::decode(records.xml());
	ASSERT_EQ(decoded.songs.size(), 2u);
	EXPECT_EQ(decoded.songs.at(0).id, 7u);
	SongItems loaded;
	loaded.load(decoded);
	auto replacement = example();
	loaded.addSong(replacement);
	EXPECT_TRUE(replacement->chart.broken);
	EXPECT_EQ(loaded.getSongId(replacement), 7u);
	EXPECT_EQ(loaded.size(), 2u);
}

TEST_F(SongCatalog, CachedHeaderRestoresTracksAndRebuildsCollation) {
	library::Header header{};
	header.folder = "Music";
	header.filename = "Music/song.ini";
	header.info.title = "Title";
	header.info.artist = "The Band";
	header.by_artist = "Old index";
	header.status = 1;
	header.music[0] = "song.ogg";
	header.music[9] = "cymbal.ogg";
	header.keyboard = true;
	header.guitars = true;
	header.drums = true;
	header.dance = true;
	header.vocals = 2;
	header.has_bpm = true;
	header.bpm = 120.0;
	Song song(header, 35);
	EXPECT_EQ(song.chart.random_index, 35);
	EXPECT_EQ(song.chart.status, library::LoadStatus::Header);
	EXPECT_EQ(song.chart.keys.artist_len, 8u);
	EXPECT_EQ(assets::path(song.chart.music.backing_audio()), fs::path("song.ogg"));
	auto const& stems = song.chart.music.stems;
	auto cymbals = std::find_if(stems.begin(), stems.end(), [](auto const& stem) {
		return std::string(stem.name) == TrackName::DRUMS_CYMBALS;
	});
	ASSERT_NE(cymbals, stems.end());
	EXPECT_EQ(assets::path({cymbals->file.data(), cymbals->file.size()}), fs::path("cymbal.ogg"));
	EXPECT_TRUE(song.hasDuet());
	EXPECT_TRUE(song.hasGuitars());
	EXPECT_TRUE(song.hasDance());
	EXPECT_TRUE(song.hasDrums());
	EXPECT_TRUE(song.hasKeyboard());
	auto copy = song.chart.cache_header();
	EXPECT_DOUBLE_EQ(copy.bpm, 120.0);
	EXPECT_EQ(copy.vocals, 2u);
	EXPECT_EQ(std::string(copy.music[9]), "cymbal.ogg");
	EXPECT_EQ(copy.artist_only, "Band,The");
	EXPECT_EQ(copy.by_artist, "Band,The__Title__Music/song.ini");
}

TEST_F(SongCatalog, BrowserSnapshotKeepsReplacedSongsAliveUntilReleased) {
	auto store = library::store();
	auto first = example();
	std::weak_ptr<Song> old = first;
	store->publish(first);
	store->publish(first);
	first.reset();
	ASSERT_TRUE(store->changed());
	auto view = store->read_changes();
	ASSERT_EQ(view.size(), 2u);
	EXPECT_EQ(view.at(0).song, view.at(1).song);
	EXPECT_FALSE(store->changed());

	store->clear();
	auto replacement = example();
	replacement->chart.info.title = "New";
	store->publish(replacement);
	auto exported = store->snapshot();
	ASSERT_EQ(exported.size(), 1u);
	EXPECT_EQ(exported.at(0).song, replacement);
	EXPECT_TRUE(store->changed());
	EXPECT_EQ(view.at(0).song->chart.info.title, "Title");
	EXPECT_FALSE(old.expired());
	view.clear();
	EXPECT_TRUE(old.expired());
}

TEST_F(SongCatalog, ChangingIgnoredWordsReplacesThePreviousRules) {
	auto& terms = config["game/sorting_ignore"];
	auto keys = [] { return UnicodeUtil::collate("The Band", "LA Song"); };
	auto original = keys();
	EXPECT_EQ("Band,The", original.first);
	EXPECT_EQ("LA Song", original.second);
	terms.value.text.clear();
	terms.value.append(assets::bytes("La"));
	auto changed = keys();
	EXPECT_EQ("The Band", changed.first);
	EXPECT_EQ("Song,LA", changed.second);
	terms.value.text.clear();
	terms.value.append(assets::bytes("T.e"));
	terms.value.append(assets::bytes("L[Aa]"));
	auto expression = keys();
	EXPECT_EQ("Band,The", expression.first);
	EXPECT_EQ("Song,LA", expression.second);
	terms.value.text.clear();
	auto unchanged = keys();
	EXPECT_EQ("The Band", unchanged.first);
	EXPECT_EQ("LA Song", unchanged.second);
	terms.value.text.clear();
	terms.value.append(assets::bytes("The"));
	EXPECT_EQ(original, keys());
}

TEST_F(SongCatalog, OldSelectionCannotMarkReplacementBroken) {
	SongItems items;
	auto playing = example();
	items.addSong(playing);
	auto next = example();
	items.addSong(next);
	items.setBroken(playing, true);
	EXPECT_TRUE(playing->chart.broken);
	EXPECT_FALSE(next->chart.broken);
	saved::Records records;
	items.save(records);
	ASSERT_EQ(records.songs.size(), 1u);
	EXPECT_FALSE(records.songs.at(0).broken);
	items.setBroken(next, true);
	saved::Records updated;
	items.save(updated);
	EXPECT_TRUE(updated.songs.at(0).broken);
}

namespace {
	struct BrowserAccess final : browser::SongAccess {
		rust::Box<library::Store> store = library::store();
		bool failSort = false;
		std::uint16_t order = 0;
		unsigned reloads = 0;
		void store_order(std::uint16_t value) override { order = value; }
		void reload() override { ++reloads; }
		bool changed() const override { return store->changed(); }
		rust::Vec<library::Live> snapshot(bool consume) override {
			return consume ? store->read_changes() : store->snapshot();
		}
		void prepare_filter(rust::Str) override {}
		library::Chart const& metadata(Song const& song) const noexcept override { return song.chart; }
		bool matches(Song const&) override { throw std::runtime_error("search failed"); }
		void set_strength() const override {
			if (failSort) throw std::runtime_error("sort failed");
		}
		std::int64_t number(library::Live const&, browser::Order) const override { return 0; }
		void log_times(rust::Slice<library::Live const>, rust::Slice<browser::Key const>) const override {}
#ifdef _WIN32
		std::int32_t compare_paths(library::Live const&, library::Live const&) const noexcept override { return 0; }
#endif
	};

	Time previewTime;
	struct PreviewClock {
		PreviewClock() {
			previewTime = Time{};
			animclock::now = [] { return previewTime; };
		}
		~PreviewClock() { animclock::now = &animclock::realNow; }
	};
}

TEST_F(SongCatalog, RefreshAndSearchKeepTheCurrentSongUntilASuccessfulReplacement) {
	BrowserAccess source;
	auto view = browser::new_browser(1);
	EXPECT_FALSE(view->selected());
	EXPECT_TRUE(view->rows().empty());
	auto first = example();
	auto second = example();
	source.store->publish(first);
	source.store->publish(second);
	view->refresh(source);
	view->navigate(1, false);
	ASSERT_EQ(view->selected(), second);

	// A failed ICU search falls back to a complete, fresh snapshot.
	source.store->clear();
	source.store->publish(second);
	source.store->publish(first);
	view->set_filter("title");
	view->refresh(source);
	ASSERT_EQ(view->visible().size(), 2u);
	EXPECT_EQ(view->target(), 0u);
	EXPECT_EQ(view->selected(), second);
	view->sort_view(source, true);
	EXPECT_EQ(view->target(), 1u);
	EXPECT_EQ(view->selected(), second);

	source.store->clear();
	std::weak_ptr<Song> old = second;
	second.reset();
	source.failSort = true;
	EXPECT_THROW(view->refresh(source), rust::Error);
	EXPECT_THROW(view->sort_view(source, false), rust::Error);
	EXPECT_FALSE(old.expired());
	EXPECT_EQ(view->selected(), old.lock());
	source.failSort = false;
	view->refresh(source);
	EXPECT_TRUE(old.expired());
	EXPECT_FALSE(view->selected());
}

TEST_F(SongCatalog, PreviewDefersRefreshAndRestartsEqualFilesOnlyAtEnd) {
	PreviewClock clock;
	BrowserAccess source;
	auto view = browser::new_browser(1);
	auto picker = browser::screen();
	auto output = playback::output();
	auto first = example();
	auto second = example();
	for (auto const& song : {first, second}) {
		song->chart.music.set_track("MAIN", assets::bytes("shared.ogg"));
		source.store->publish(song);
	}
	view->refresh(source);
	auto preview = [&] { return view->preview(*picker, source, *output); };
	previewTime += 299ms;
	EXPECT_FALSE(preview().replace);
	previewTime += 1ms;
	auto start = preview();
	ASSERT_TRUE(start.replace);
	EXPECT_EQ(start.song, first);
	EXPECT_FALSE(start.notes);
	view->navigate(1, false);
	EXPECT_FALSE(preview().replace);
	output->pause(true);
	previewTime += 800ms;
	EXPECT_FALSE(preview().replace);
	EXPECT_EQ(view->selected(), second);
	output->pause(false);
	auto restart = preview();
	EXPECT_TRUE(restart.replace);
	EXPECT_EQ(restart.song, first);
	source.store->clear();
	previewTime += 200ms;
	EXPECT_FALSE(preview().replace);
	EXPECT_TRUE(source.store->changed());
	previewTime += 300ms;
	auto silence = preview();
	EXPECT_TRUE(silence.replace);
	EXPECT_FALSE(silence.song);
	EXPECT_FALSE(source.store->changed());
	EXPECT_FALSE(preview().replace);
}

TEST_F(SongCatalog, NavigationUsesLiveSelectionAndPersistsOnlyExplicitSortChanges) {
	BrowserAccess source;
	auto view = browser::new_browser(1);
	auto picker = browser::screen();
	auto first = example();
	auto second = example();
	source.store->publish(first);
	source.store->publish(second);
	view->refresh(source);
	using Button = input::NavButton;
	auto press = [&](Button button) {
		return view->control(*picker, source, button, input::NavMenu::NONE, true);
	};
	press(Button::END);
	EXPECT_EQ(view->selected(), second);
	desktop::ScreenInput key{};
	key.pressed = true;
	key.code = 43;
	EXPECT_TRUE(view->key_input(*picker, source, key));
	EXPECT_EQ(source.order, 2u);
	EXPECT_EQ(view->selected(), second);
	key.code = 21;
	EXPECT_FALSE(view->key_input(*picker, source, key));
	EXPECT_EQ(source.reloads, 0u);
	key.modified = true;
	EXPECT_FALSE(view->key_input(*picker, source, key));
	EXPECT_EQ(source.reloads, 1u);
	key.code = 65;
	EXPECT_FALSE(view->key_input(*picker, source, key));
	EXPECT_EQ(view->kind(), 1u);
	EXPECT_TRUE(view->visible().empty());
	press(Button::CANCEL);
	EXPECT_EQ(view->kind(), 0u);
	EXPECT_EQ(view->visible().size(), 2u);
	EXPECT_EQ(press(Button::START).action, browser::Action::Play);
	EXPECT_EQ(source.order, 2u);
}

TEST_F(SongCatalog, RestoredUnicodeKeysUseWholeFieldsAndLowestMatchingId) {
	SongItems items;
	saved::Records rows;
	rows.songs.push_back({19, "The É__cho", "AB__C", false});
	rows.songs.push_back({3, "É__CHO,THE", "ab__c", true});
	rows.songs.push_back({3, "É__CHO,THE", "ab__d", false});
	items.load(rows);
	auto song = example();
	song->chart.info.artist = "The é__cho";
	song->chart.info.title = "AB__c";
	song->chart.collate(assets::bytes("é__cho,The"), assets::bytes("AB__c"), assets::bytes("test.txt"));
	ASSERT_EQ(items.lookup(song), 3u);
	items.addSong(song);
	EXPECT_EQ(items.getSongId(song), 3u);
	EXPECT_TRUE(song->chart.broken);
	EXPECT_EQ(items.lookup(20u), "É__CHO,THE - ab__d");
	EXPECT_EQ(items.size(), 3u);
}

namespace {
	struct PickerControls final : browser::Controls {
		std::vector<SongPtr> queued;
		SongPtr preview;
		unsigned starts = 0, errors = 0, replacements = 0, saves = 0;
		std::string lastOption;
		std::string screen;
		bool showLogo = false;
		std::size_t queue_size() const override { return queued.size(); }
		void append(SongPtr song) override { queued.push_back(std::move(song)); }
		void load_error() override { ++errors; }
		void start_queue() override { ++starts; }
		void shuffle() override { std::reverse(queued.begin(), queued.end()); }
		void clear_queue() override { queued.clear(); }
		void selected_option(rust::Str name) override { lastOption = std::string(name); }
		void activate(rust::Str name) override { screen = std::string(name); }
		void save_order() override { ++saves; }
		void logo(bool show) override { showLogo = show; }
		bool has_preview() const noexcept override { return bool(preview); }
		library::Chart& preview_chart() override { return preview->chart; }
		void load_notes(SongPtr const&) override { FAIL() << "Unexpected notes"; }
		void replace_media(SongPtr song) override {
			++replacements;
			preview = std::move(song);
		}
		bool suppress_center() const override { return false; }
		bool videos_enabled() const override { return true; }
		void background(rust::Slice<std::uint8_t const>) override { FAIL() << "Unexpected background"; }
		void start_video() override { FAIL() << "Unexpected video"; }
	};
}

TEST_F(SongCatalog, BrowserChecksNormalPlayButAppendsDirectlyFromThePlaylistMenu) {
	BrowserAccess source;
	PickerControls host;
	auto view = browser::new_browser(1);
	auto picker = browser::screen();
	auto output = playback::output();
	auto song = example();
	source.store->publish(song);
	view->refresh(source);
	browser::Labels labels{};
	labels.playlist[0] = "Play queue";
	picker->enter(std::move(labels));
	using Button = input::NavButton;
	using Menu = input::NavMenu;
	auto press = [&](Button button, Menu menu = Menu::NONE) {
		view->dispatch(*picker, source, host, *output, button, menu);
	};
	press(Button::PAUSE);
	EXPECT_TRUE(output->paused());
	press(Button::PAUSE);
	EXPECT_FALSE(output->paused());
	press(Button::NONE, Menu::B_NEXT);
	press(Button::START);
	ASSERT_EQ(host.queued.size(), 1u);
	EXPECT_EQ(host.queued.front(), song);
	EXPECT_EQ(host.starts, 0u);
	song->chart.status = library::LoadStatus::ParserError;
	press(Button::START);
	EXPECT_EQ(host.errors, 1u);
	EXPECT_EQ(host.starts, 1u);
	EXPECT_EQ(host.queued.size(), 1u);
	press(Button::NONE, Menu::B_NEXT);
	press(Button::START);
	press(Button::START);
	EXPECT_EQ(host.errors, 1u);
	EXPECT_EQ(host.starts, 2u);
	EXPECT_EQ(host.lastOption, "Play queue");
	ASSERT_EQ(host.queued.size(), 2u);
	EXPECT_EQ(host.queued.back(), song);
	press(Button::NONE, Menu::B_PREV);
	press(Button::NONE, Menu::A_NEXT);
	EXPECT_EQ(host.saves, 1u);
}

TEST_F(SongCatalog, BrowserRetainsPreviewUntilIdleAndReleasesItOnLibraryClear) {
	PreviewClock clock;
	BrowserAccess source;
	PickerControls host;
	auto view = browser::new_browser(1);
	auto picker = browser::screen();
	auto output = playback::output();
	host.preview = example();
	host.preview->chart.music.set_track("MAIN", assets::bytes("old.ogg"));
	picker->select_preview(browser::Preview::Restart, host.preview->chart.music);
	auto update = [&] { view->update_player(*picker, source, host, *output); };
	previewTime += 299ms;
	update();
	EXPECT_TRUE(host.showLogo);
	EXPECT_TRUE(host.preview);
	EXPECT_EQ(host.replacements, 0u);
	previewTime += 1ms;
	update();
	EXPECT_FALSE(host.preview);
	EXPECT_EQ(host.replacements, 1u);
	update();
	EXPECT_EQ(host.replacements, 1u);
}
