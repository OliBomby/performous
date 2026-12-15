#include "game/players.hh"
#include "game/unicode.hh"
#include <gtest/gtest.h>

TEST(Profiles, EmptyPictureIsOptional) {
	auto players = profiles::new_profiles();
	players->load(saved::decode(R"(<performous><players><player name="Singer" id="3"><picture/></player></players></performous>)").players, profiles::resources());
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
	players->load(std::move(people), profiles::resources());
	auto entry = profiles::score_entry();
	entry->control(input::NavButton::RIGHT, *players, profiles::resources(), true);
	const std::uint8_t name[] = {'A', 'N', 'D', 'R', 'E'};
	entry->type_name(*players, profiles::resources(), {name, sizeof(name)}, false);
	EXPECT_EQ(players->count(), 2u);
	EXPECT_EQ(players->selected_id().id, 5u);
	entry->control(input::NavButton::LEFT, *players, profiles::resources(), true);
	for (std::size_t i = 0; i < sizeof(name); ++i)
		entry->type_name(*players, profiles::resources(), {}, true);
	EXPECT_EQ(players->count(), 3u);
	EXPECT_EQ(players->selected_id().id, 6u);
	collator.swap(UnicodeUtil::m_searchCollator);
}
