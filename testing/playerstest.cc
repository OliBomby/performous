#include "game/players.hh"
#include "game/unicode.hh"
#include <gtest/gtest.h>

TEST(Profiles, OrderedByIdAndSelectionRestoredByName) {
	Players players;
	players.advance(-1);
	EXPECT_TRUE(players.isEmpty());
	players.addPlayer("Bob", "", 4);
	players.addPlayer("Chris", "", 7);
	players.update();
	players.advance(-1);
	EXPECT_EQ(players.current().name, "Chris");
	players.addPlayer("Alice", "", 1);
	players.addPlayer("Bob", "", 7);
	EXPECT_EQ(players.count(), 2u);
	players.update();
	EXPECT_EQ(players.current().name, "Chris");
	EXPECT_EQ(players.currentId(), 2u);
	EXPECT_EQ(players.count(), 4u);
	EXPECT_EQ(players.lookup("Bob"), 4u);
	EXPECT_EQ(players.lookup(8u), "Bob");
	EXPECT_EQ(players[-3].id, 4u);
	EXPECT_EQ(players[8].name, "Alice");
	players.advance(10);
	EXPECT_EQ(players.current().name, "Alice");
}

TEST(Profiles, OriginalZeroIdAssignment) {
	Players players;
	players.addPlayer("First");
	players.addPlayer("Second");
	players.update();
	EXPECT_EQ(players.count(), 1u);
	EXPECT_EQ(players.lookup(0u), "First");
	EXPECT_FALSE(players.lookup("Second"));
}

TEST(Profiles, XmlRoundTrip) {
	Players players;
	players.addPlayer("A & B", "", 2);
	players.addPlayer("Summer 夏", "", 4);
	xmlpp::Document doc;
	auto root = doc.create_root_node("players");
	players.save(root);
	Players loaded;
	loaded.load(root->find("/players/player"));
	EXPECT_EQ(loaded.count(), 2u);
	EXPECT_EQ(loaded.current().name, "A & B");
	EXPECT_EQ(loaded.lookup(4u), "Summer 夏");
}

TEST(Profiles, EmptyPictureIsOptional) {
	xmlpp::Document doc;
	auto root = doc.create_root_node("players");
	auto player = xmlpp::add_child_element(root, "player");
	player->set_attribute("name", "Singer");
	player->set_attribute("id", "3");
	xmlpp::add_child_element(player, "picture");
	Players players;
	players.load(root->find("/players/player"));
	EXPECT_EQ(players.current().name, "Singer");
	EXPECT_TRUE(players.current().picture.empty());
}

TEST(Profiles, FilterMatchesAccentsAndRestoresSelection) {
	icu::ErrorCode error;
	std::unique_ptr<icu::RuleBasedCollator> collator(
		dynamic_cast<icu::RuleBasedCollator*>(icu::Collator::createInstance(icu::Locale::getEnglish(), error)));
	ASSERT_TRUE(collator && !error.isFailure());
	collator->setStrength(icu::Collator::PRIMARY);
	collator.swap(UnicodeUtil::m_searchCollator);
	Players players;
	players.addPlayer("Cat", "", 4);
	players.addPlayer("André", "", 5);
	players.addPlayer("Andrea", "", 6);
	players.update();
	players.advance(1);
	players.setFilter("ANDRE");
	EXPECT_EQ(players.count(), 2u);
	EXPECT_EQ(players.current().id, 5u);
	players.advance(-1);
	players.setFilter("");
	EXPECT_EQ(players.current().id, 6u);
	collator.swap(UnicodeUtil::m_searchCollator);
}
