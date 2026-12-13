#include "game/configuration.hh"
#include "game/songitems.hh"
#include <gtest/gtest.h>

namespace {
	class SongCatalog: public testing::Test {
		Config original;
	protected:
		void SetUp() override {
			original.swap(config);
			auto& terms = config["game/sorting_ignore"];
			terms.setType("string_list");
			terms.setValue(ConfigItem::StringList{"The"});
		}
		void TearDown() override { original.swap(config); }

		SongPtr example() {
			auto song = std::make_shared<Song>();
			song->artist = "The Band";
			song->title = "Title";
			song->collateByArtistOnly = "Band,The";
			song->collateByTitleOnly = "Title";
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
	first->setBroken(true);
	auto second = example();
	items.addSong(second);
	EXPECT_EQ(items.size(), 1u);
	EXPECT_EQ(items.getSong(0), second);
	EXPECT_TRUE(second->isBroken());
	EXPECT_THROW(items.getSongId(first), std::logic_error);
	EXPECT_EQ(items.lookup(0u), "The Band - Title");
}

TEST_F(SongCatalog, SavedOrderAndLiveFlag) {
	SongItems items;
	items.addSongItem("Other", "Title", false, 14);
	items.addSongItem("The Band", "Title", false, 7);
	auto song = example();
	items.addSong(song);
	song->setBroken(true);
	xmlpp::Document doc;
	auto root = doc.create_root_node("songs");
	items.save(root);
	auto nodes = root->find("/songs/song");
	ASSERT_EQ(nodes.size(), 2u);
	EXPECT_EQ(dynamic_cast<xmlpp::Element&>(**nodes.begin()).get_attribute("id")->get_value(), "7");
	SongItems loaded;
	loaded.load(nodes);
	auto replacement = example();
	loaded.addSong(replacement);
	EXPECT_TRUE(replacement->isBroken());
	EXPECT_EQ(loaded.getSongId(replacement), 7u);
	EXPECT_EQ(loaded.size(), 2u);
}
