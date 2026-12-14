use performous_core::browser::{
    ffi::{Key, Order, Tracks},
    new_browser,
};

fn rows() -> [Key<'static>; 4] {
    let data: [(&[u8], i64); 4] = [(b"z", 20), (b"B", 10), (b"z", 10), ("é".as_bytes(), -1)];
    std::array::from_fn(|index| {
        let (text, number) = data[index];
        Key {
            index,
            selected: index == 2,
            number,
            text,
        }
    })
}

#[test]
fn orders_preserve_ties_until_the_final_reversal() {
    for mode in 0..11 {
        let mut browser = new_browser(mode);
        let mut keys = rows();
        browser.arrange(&mut keys, false);
        let mut expected = match browser.order() {
            Order::Random => [3, 1, 2, 0],
            Order::Path | Order::Score | Order::MostSung | Order::FileTime => [0, 1, 2, 3],
            _ => [1, 0, 2, 3],
        };
        assert_eq!(browser.visible(), expected);
        assert_eq!(browser.visible()[browser.target()], 2);
        browser.arrange(&mut keys, true);
        expected.reverse();
        assert_eq!(browser.visible(), expected);
        assert_eq!(browser.visible()[browser.target()], 2);
    }
}

#[test]
fn text_prefix_ties_and_repeated_selections_keep_byte_order() {
    let titles: [&[u8]; 10] = [
        b"abcdefghy",
        b"abcdefghx",
        b"abcdefgh",
        b"abcdefghx",
        b"abc\0\0",
        b"abc",
        b"abc\0",
        b"",
        b"\xff",
        b"\x80",
    ];
    for mode in [1, 2] {
        let mut browser = new_browser(mode);
        for descending in [false, true] {
            let mut keys: Vec<_> = titles
                .iter()
                .enumerate()
                .map(|(index, text)| Key {
                    index,
                    selected: matches!(index, 1 | 3),
                    number: 0,
                    text,
                })
                .collect();
            browser.arrange(&mut keys, descending);
            let mut expected = [7, 5, 6, 4, 2, 1, 3, 0, 9, 8];
            if descending {
                expected.reverse();
            }
            assert_eq!(browser.visible(), expected);
            assert_eq!(browser.target(), if descending { 3 } else { 5 });
        }
    }
}

#[test]
fn wrap_navigation_and_reset_on_missing_selection() {
    let mut browser = new_browser(999);
    browser.navigate(-100, true);
    assert_eq!(browser.target(), 0);
    browser.change_order(-1);
    assert_eq!(browser.order(), Order::Creator);
    browser.change_order(1);
    assert_eq!(browser.order(), Order::Random);
    browser.arrange(&mut rows(), false);
    browser.navigate(-1, false);
    assert_eq!(browser.target(), 3);
    browser.navigate(-10, true);
    assert_eq!(browser.target(), 1);
    browser.navigate(10, true);
    assert_eq!(browser.target(), 3);
    browser.arrange(&mut rows()[..2], true);
    assert_eq!(browser.target(), 0);
}

#[test]
fn all_track_combinations_and_function_key_cycles() {
    let mut browser = new_browser(0);
    for mask in 0..64 {
        let t = Tracks {
            dance: mask & 1 != 0,
            vocals: mask & 2 != 0,
            duet: mask & 4 != 0,
            guitars: mask & 8 != 0,
            drums: mask & 16 != 0,
            keyboard: mask & 32 != 0,
        };
        for flag in [
            true,
            t.dance,
            t.vocals,
            t.duet,
            t.guitars,
            t.drums || t.keyboard,
            t.vocals && t.guitars && (t.drums || t.keyboard),
        ] {
            assert_eq!(browser.accepts(t), flag);
            browser.change_kind(1);
        }
    }
    browser.change_kind(-1);
    assert_eq!(browser.kind(), 6);
    for (category, expected) in [
        (2, 2),
        (2, 3),
        (2, 0),
        (3, 4),
        (3, 5),
        (4, 6),
        (4, 0),
        (1, 1),
        (1, 0),
    ] {
        browser.cycle(category);
        assert_eq!(browser.kind(), expected);
    }
}

#[test]
fn web_queries_only_change_the_order_for_recognized_pairs() {
    use performous_core::browser::web_order;
    for (field, order) in [
        ("artist", Order::Artist),
        ("title", Order::Title),
        ("language", Order::Language),
        ("edition", Order::Edition),
        ("creator", Order::Creator),
    ] {
        for direction in ["ascending", "descending"] {
            let query = web_order(&format!("sort={field}&order={direction}"));
            assert!(query.valid);
            assert_eq!(query.order, order);
            assert_eq!(query.descending, direction == "descending");
        }
    }
    for query in [
        "",
        "sort=score&order=ascending",
        "sort=artist&order=asc",
        "order=ascending&sort=title",
    ] {
        assert!(!web_order(query).valid);
    }
}

#[test]
fn cancel_unwinds_jukebox_menu_search_and_filter_before_leaving() {
    use performous_core::browser::{
        ffi::{Action, Axis, Button, Context},
        screen,
    };
    let mut picker = screen();
    let mut context = Context {
        searching: true,
        filtered: true,
        ..Default::default()
    };
    for _ in 0..3 {
        picker.handle(Button::Other, Axis::PrevB, context);
    }
    assert_eq!(picker.menu, 4);
    picker.handle(Button::Start, Axis::Other, context);
    assert!(picker.jukebox);
    assert_eq!(picker.menu, 1);
    let seek = picker.handle(Button::Other, Axis::NextB, context);
    assert_eq!((seek.action, seek.amount), (Action::Seek, -5));
    let page = picker.handle(Button::PageUp, Axis::Other, context);
    assert_eq!((page.action, page.amount), (Action::Advance, -10));
    picker.handle(Button::Cancel, Axis::Other, context);
    assert!(!picker.jukebox);
    picker.handle(Button::Other, Axis::PrevB, context);
    assert_eq!(picker.menu, 2);
    picker.handle(Button::Cancel, Axis::Other, context);
    assert_eq!(picker.menu, 1);
    for expected in [Action::ClearSearch, Action::Filter, Action::Intro] {
        assert_eq!(
            picker.handle(Button::Cancel, Axis::Other, context).action,
            expected
        );
        if context.searching {
            context.searching = false;
        } else {
            context.filtered = false;
        }
    }
}

#[test]
fn playlist_and_controller_input_priority() {
    use performous_core::browser::{
        ffi::{Action, Axis, Button, Context},
        screen,
    };
    let mut picker = screen();
    let mut ctx = Context::default();
    picker.handle(Button::Other, Axis::NextB, ctx);
    assert_eq!(picker.menu, 0);
    assert_eq!(
        picker.handle(Button::Start, Axis::Other, ctx).action,
        Action::Playlist
    );
    ctx.menu_open = true;
    assert_eq!(
        picker.handle(Button::Start, Axis::NextA, ctx).action,
        Action::MenuMove
    );
    assert_eq!(
        picker.handle(Button::Pause, Axis::NextA, ctx).action,
        Action::Pause
    );
    assert_eq!(
        picker.handle(Button::Start, Axis::Other, ctx).action,
        Action::MenuAction
    );
    ctx.menu_open = false;
    ctx.playlist_empty = true;
    assert_eq!(
        picker.handle(Button::Start, Axis::Other, ctx).action,
        Action::Queue
    );
    assert_eq!(picker.menu, 1);
    assert_eq!(
        picker.handle(Button::Start, Axis::Other, ctx).action,
        Action::Play
    );
    ctx.empty = true;
    assert_eq!(
        picker.handle(Button::Start, Axis::Other, ctx).action,
        Action::Idle
    );
}

#[test]
fn covers_and_overlapping_instrument_sprites() {
    use performous_core::browser::{covers, ffi::Instruments, icons, jukebox_title, pulse};
    let frame = covers(3.0, 3, 10, 0.6, 1.8);
    assert_eq!(frame.count, 8);
    assert_eq!(frame.entries[2].index, 3);
    assert_eq!(frame.entries[2].brightness, 1.8);
    assert_eq!(frame.entries[2].y, 0.3);
    assert_eq!(covers(0.0, 0, 1, 1.0, 1.0).count, 1);
    assert_eq!(covers(0.0, 0, 0, 1.0, 1.0).count, 0);
    let full = icons(
        Instruments {
            vocals: 3,
            dance: true,
            drums: true,
            guitar: true,
            coop: true,
            rhythm: true,
            bass: true,
        },
        0.4,
        0.1,
    );
    assert_eq!(full.count, 8);
    assert_eq!(full.entries.map(|i| i.sprite), [6, 4, 2, 2, 2, 3, 1, 1]);
    assert_eq!(pulse(0.0, 0.5, &[0.0, 0.5], true, 0.0), 2.0);
    assert_eq!(pulse(0.0, 0.25, &[0.0, 0.5], true, 0.0), 1.0);
    assert!(pulse(1.0, 0.0, &[0.0, 0.0], false, 0.0).is_finite());
    assert!(jukebox_title(2.99, 60.0, true));
    assert!(!jukebox_title(3.0, 60.0, true));
    assert!(jukebox_title(58.0, 60.0, true));
    assert!(jukebox_title(10.0, 60.0, false));
}
