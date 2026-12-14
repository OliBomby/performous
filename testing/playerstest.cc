#include "game/players.hh"
#include "game/unicode.hh"
#include <gtest/gtest.h>

TEST(Profiles, EmptyPictureIsOptional) {
	auto players = profiles::new_profiles();
	profiles::load(*players, saved::decode(R"(<performous><players><player name="Singer" id="3"><picture/></player></players></performous>)").players);
	EXPECT_EQ(std::string(players->current_name()), "Singer");
	EXPECT_TRUE(players->picture(0).empty());
}

TEST(Profiles, FilterMatchesAccentsAndRestoresSelection) {
	icu::ErrorCode error;
	std::unique_ptr<icu::RuleBasedCollator> collator(
		dynamic_cast<icu::RuleBasedCollator*>(icu::Collator::createInstance(icu::Locale::getEnglish(), error)));
	ASSERT_TRUE(collator && !error.isFailure());
	collator->setStrength(icu::Collator::PRIMARY);
	collator.swap(UnicodeUtil::m_searchCollator);
	auto players = profiles::new_profiles();
	rust::Vec<saved::Player> people;
	people.push_back({4, true, "Cat", ""});
	people.push_back({5, true, "André", ""});
	people.push_back({6, true, "Andrea", ""});
	profiles::load(*players, std::move(people));
	auto entry = profiles::score_entry();
	entry->navigate(input::NavButton::RIGHT, *players, true);
	profiles::filter(*players, "ANDRE");
	EXPECT_EQ(players->count(), 2u);
	EXPECT_EQ(players->selected_id().id, 5u);
	entry->navigate(input::NavButton::LEFT, *players, true);
	profiles::filter(*players, "");
	EXPECT_EQ(players->selected_id().id, 6u);
	collator.swap(UnicodeUtil::m_searchCollator);
}
