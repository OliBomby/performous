use performous_core::{
    input::ffi::DevType,
    instrument::{displayed_score, menu, participate, popup},
};

#[test]
fn participation_waits_for_join_then_expires_on_the_twentieth_inactive_note() {
    let mut player = participate(10.);
    assert!(player.joining(12.999));
    assert!(!player.joining(13.));
    assert!(!player.show_pause_menu(true));
    assert!(player.show_pause_menu(false));
    assert!(!player.show_pause_menu(false));
    for _ in 0..50 {
        player.note_passed(12.99);
    }
    assert_eq!(player.passed, 0);
    for _ in 0..19 {
        player.note_passed(13.);
    }
    assert!(!player.dead());
    player.note_passed(14.);
    assert!(player.dead());
    assert_eq!(player.count(14., 16.), "");
    player.active();
    assert!(!player.dead());
    let mut unjoined = participate(f64::NAN);
    unjoined.active();
    assert!(unjoined.dead());
}

#[test]
fn countdown_and_popup_boundaries_preserve_the_original_frame_order() {
    let mut player = participate(-2.);
    assert_eq!(player.join_time, -1.);
    for (time, text) in [
        (0.99, ""),
        (1.0, "- 3 -"),
        (1.9, ""),
        (2.0, "- 2 -"),
        (3.0, "- 1 -"),
        (4.0, "Rock On!"),
        (4.1, ""),
        (5.0, ""),
    ] {
        assert_eq!(player.count(time, 5.), text);
    }
    let mut mid = participate(6.);
    assert_eq!(mid.count(6., 1.), "- 3 -");
    assert_eq!(mid.count(10., 1.), "");
    assert!(!popup(0.999).reverse);
    assert!(popup(1.).reverse);
    assert_eq!(popup(0.5).alpha, 0.5);
    assert_eq!(popup(0.5).depth, 0.25);
    assert_eq!(displayed_score(0.5, 50.), 25);
    assert_eq!(displayed_score(1e8, 1.), 10000);
    assert_eq!(displayed_score(f64::NAN, 1.), 0);
}

#[test]
fn menu_key_hints_and_arrow_placement_follow_the_instrument() {
    let panel = |device, keyboard, lefty| menu(device, keyboard, lefty, 1.0, 0.6, 0.1, 5);
    let mut right = panel(DevType::GUITAR, true, false);
    let left = panel(DevType::GUITAR, true, true);
    let drums = panel(DevType::DRUMS, true, false);
    let pad = panel(DevType::DANCEPAD, true, false);
    assert_eq!((right.left_key, right.right_key), (b'1', b'2'));
    assert_eq!((left.left_key, left.right_key), (b'Z', b'X'));
    assert_eq!((drums.left_key, drums.right_key), (b'U', b'P'));
    assert!(drums.drum_keys && drums.up_down && !right.up_down);
    assert_eq!((drums.left, drums.right), (right.right, right.left));
    assert!(pad.up_down && !pad.drum_keys);
    assert_eq!((pad.left_key, pad.right_key), (0, 0));
    assert_eq!(panel(DevType::DRUMS, false, true).left_key, 0);
    assert_eq!(right.scale, 0.5);
    let y = right.y;
    right.advance(0.31);
    right.advance(0.2);
    assert_eq!(right.y, y + right.step + right.step);
    assert_eq!(right.widest, 0.31 + 2. * right.step + 0.2);
}
