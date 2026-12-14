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
