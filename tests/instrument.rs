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

use performous_core::{
    input::{
        GENERIC_CANCEL, GENERIC_START, GUITAR_GODMODE, GUITAR_GREEN, GUITAR_PICK_UP, GUITAR_RED,
        GUITAR_WHAMMY,
        ffi::{NavButton, SourceType},
    },
    instrument::ffi::{Action, Control, Dispatch},
};

fn press(device: DevType, button: u32) -> Control {
    Control {
        device,
        keyboard: false,
        lefty: false,
        menu: false,
        source: SourceType::JOYSTICK,
        nav: NavButton::NONE,
        button,
        value: 1.0,
    }
}

#[test]
fn dance_releases_finish_holds_in_the_menu_and_menu_presses_never_hit_mines() {
    let mut player = participate(-5.);
    let mut event = press(DevType::DANCEPAD, 3);
    event.menu = true;
    event.nav = NavButton::START;
    let close = player.route(event, 0.);
    assert_eq!(
        (close.action, close.dispatch),
        (Action::Close, Dispatch::Adjust)
    );
    event.value = -0.0;
    let release = player.route(event, 0.);
    assert_eq!(
        (release.action, release.dispatch),
        (Action::Idle, Dispatch::Play)
    );
    event.value = 0.1;
    event.menu = false;
    let open = player.route(event, 0.);
    assert_eq!((open.action, open.dispatch), (Action::Open, Dispatch::Play));
    for button in [10, GENERIC_CANCEL, u32::MAX] {
        assert_eq!(
            player.route(Control { button, ..event }, 0.).dispatch,
            Dispatch::Skip
        );
    }
}

#[test]
fn drum_layers_mirror_only_specific_pads_and_keep_the_original_navigation() {
    let mut player = participate(-5.);
    for layer in 0..=8 {
        for pad in 0..=10 {
            let code = layer << 8 | pad;
            let mut event = press(DevType::DRUMS, code);
            event.lefty = true;
            event.menu = true;
            event.nav = NavButton::LEFT;
            let route = player.route(event, 0.);
            let expected = match layer {
                0 | 1 if (1..=4).contains(&pad) => 5 - pad,
                2 if pad == 2 || pad == 3 => 5 - pad,
                _ => pad,
            };
            assert_eq!(route.button, layer << 8 | expected);
            assert_eq!(route.panel, expected);
            assert_eq!(route.flash, layer < 8 && pad < 10);
            assert!(!route.hold);
            assert_eq!(route.action, Action::Decrease);
            assert_eq!(route.fret_action, 0);
            event.source = SourceType::MIDI;
            assert_eq!(player.route(event, 0.).button, code);
        }
    }
}

#[test]
fn guitar_animations_and_menu_actions_precede_gameplay() {
    let mut player = participate(0.);
    player.passed = 20;
    let mut event = press(DevType::GUITAR, GUITAR_PICK_UP);
    let pick = player.route(event, -2.01);
    assert!(!player.dead());
    assert_eq!(pick.dispatch, Dispatch::Reopen);
    assert!(pick.flash && !pick.hold && pick.panel == 0);
    assert_eq!(player.route(event, -2.).dispatch, Dispatch::Play);
    for button in [GUITAR_WHAMMY, GUITAR_GODMODE] {
        let special = player.route(Control { button, ..event }, -3.);
        assert_eq!(special.dispatch, Dispatch::Play);
        assert!(!special.flash && !special.hold);
    }
    event.menu = true;
    event.nav = NavButton::DOWN;
    event.button = GUITAR_GREEN;
    let green = player.route(event, 0.);
    assert_eq!((green.action, green.fret_action), (Action::Next, -1));
    assert!(green.flash && green.hold && green.panel == 1);
    event.button = GUITAR_RED;
    assert_eq!(player.route(event, 0.).fret_action, 1);
    event.value = 0.;
    let release = player.route(event, 0.);
    assert_eq!(release.dispatch, Dispatch::Adjust);
    assert!(release.hold && !release.flash);
    assert_eq!((release.action, release.fret_action), (Action::Idle, 0));
    event.menu = false;
    event.button = GENERIC_START;
    let open = player.route(event, 0.);
    assert_eq!((open.action, open.dispatch), (Action::Open, Dispatch::Skip));
    event.button = GENERIC_CANCEL;
    assert_eq!(player.route(event, 0.).button, GUITAR_GODMODE);
    event.keyboard = true;
    assert_eq!(player.route(event, 0.).button, GENERIC_CANCEL);
}
