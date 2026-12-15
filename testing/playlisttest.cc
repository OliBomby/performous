#include "common.hh"

#include "game/playlist.hh"

namespace {
	void fill(PlayList& list, unsigned count) {  // PlayList holds a mutex, so it can't be returned by value
		for (unsigned i = 0; i < count; ++i) list.addSong(std::make_shared<Song>(library::empty_chart(std::rand())));
	}
}

TEST(PlayList, OutOfRangeIndicesAreIgnored) {
	// Indices come from web clients (/api/remove, /api/move): they used to erase/rotate out of bounds.
	PlayList list;
	fill(list, 2);
	EXPECT_FALSE(list.removeSong(4000000000u));
	EXPECT_FALSE(list.removeSong(2));
	list.swap(0, 7);
	list.move(9, 0);
	list.move(0, 9);
	EXPECT_EQ(list.getSong(2), nullptr);
	EXPECT_EQ(list.getList().size(), 2u);
}

TEST(PlayList, ValidIndicesStillWork) {
	PlayList list;
	fill(list, 3);
	auto first = list.getList()[0];
	auto last = list.getList()[2];
	list.swap(0, 2);
	EXPECT_EQ(list.getList()[0], last);
	EXPECT_EQ(list.getList()[2], first);
	EXPECT_TRUE(list.removeSong(1));
	EXPECT_EQ(list.getList().size(), 2u);
	EXPECT_EQ(list.getSong(0), last);
	EXPECT_EQ(list.getList().size(), 1u);
}

TEST(PlayList, WebEditsKeepAnInProgressFrameValid) {
	PlayList list;
	fill(list, 4);
	auto frame = list.snapshot();
	EXPECT_EQ(list.snapshot(), frame);
	list.move(3, 0);
	EXPECT_EQ(list.getNext(), frame->at(3));
	list.move(0, 2);
	EXPECT_EQ(list.getNext(), frame->at(1));
	list.clear();
	EXPECT_TRUE(list.isEmpty());
	EXPECT_EQ(list.getNext(), nullptr);
	EXPECT_EQ(frame->size(), 4u);
	EXPECT_NE(frame->front(), nullptr);
}

TEST(PlayList, PopupMovesRemovesAndPlaysFromTheLiveQueue) {
	using playlist::Update;
	using B = input::NavButton;
	using M = input::NavMenu;
	PlayList queue;
	fill(queue, 2);
	auto viewer = playlist::list();
	auto rebuild = [&] {
		rust::Vec<rust::String> rows;
		for (auto const& song: *queue.snapshot()) rows.emplace_back(song->info.title);
		rows.emplace_back("More");
		viewer->rebuild(std::move(rows));
	};
	auto press = [&](B button, M menu = M::NONE) {
		input::Action event{};
		event.button = button;
		event.menu = menu;
		return queue.dispatch(*viewer, event);
	};

	rebuild();
	auto original = queue.snapshot();
	ASSERT_EQ(press(B::START).update, Update::Show);
	press(B::NONE, M::A_NEXT);
	press(B::NONE, M::A_NEXT);
	EXPECT_EQ(queue.snapshot(), original);
	ASSERT_EQ(press(B::START).update, Update::Rebuild);
	auto moved = queue.snapshot();
	EXPECT_EQ(moved->front(), original->back());
	EXPECT_EQ(moved->back(), original->front());

	rebuild();
	ASSERT_EQ(press(B::START).update, Update::Show);
	press(B::NONE, M::A_NEXT);
	ASSERT_EQ(press(B::START).update, Update::Rebuild);
	ASSERT_EQ(queue.snapshot()->size(), 1u);
	EXPECT_EQ(queue.snapshot()->front(), original->front());

	rebuild();
	ASSERT_EQ(press(B::START).update, Update::Show);
	auto play = press(B::START);
	EXPECT_EQ(play.update, Update::Play);
	EXPECT_EQ(play.song, original->front());
	EXPECT_TRUE(queue.snapshot()->empty());
	EXPECT_EQ(original->size(), 2u);
	EXPECT_EQ(moved->size(), 2u);
}
