use performous_core::playlist::{
    covers,
    ffi::{Action, Schedule, Viewer},
};

#[test]
fn navigation_cancels_the_countdown_and_button_takes_precedence() {
    use performous_core::input::ffi::{NavButton, NavMenu};
    for (button, dir, overlay, expected) in [
        (NavButton::CANCEL, NavMenu::B_NEXT, true, Action::Close),
        (NavButton::CANCEL, NavMenu::A_PREV, false, Action::Options),
        (NavButton::PAUSE, NavMenu::B_NEXT, false, Action::Pause),
        (NavButton::START, NavMenu::A_PREV, true, Action::Activate),
        (NavButton::NONE, NavMenu::A_PREV, true, Action::Previous),
        (NavButton::NONE, NavMenu::B_NEXT, false, Action::Next),
        (NavButton::NONE, NavMenu::NONE, false, Action::Idle),
    ] {
        let mut screen = Viewer::default();
        assert!(!screen.timed_out(0.001));
        assert!(screen.timed_out(0.0));
        assert_eq!(screen.handle(button, dir, overlay), expected);
        assert!(!screen.timed_out(0.0));
    }
}

#[test]
fn timestamps_truncate_at_display_time_and_wrap_at_midnight() {
    let mut time = Schedule::default();
    assert_eq!(time.caption(1, "", "", 45.5, 15), "#1:  -  +00:00:00");
    assert_eq!(time.caption(2, "A", "B", 59.5, 15), "#2: A - B +00:01:00");
    assert_eq!(
        time.caption(3, "A", "BC", 86400.0, 0),
        "#3: A - BC +00:02:15"
    );
    assert_eq!(
        time.caption(4, "A", "Bé", 0.0, 0),
        "#4: A - Bé +00:02:15                           >"
    );
    assert_eq!(time.caption(5, "A", "B", 0.0, 0), "#5: A - B +00:02:15");
}

#[test]
fn invalid_duration_does_not_spoil_later_entries() {
    let mut time = Schedule::default();
    for invalid in [f64::NAN, -5.0, f64::INFINITY] {
        time.caption(1, "", "", invalid, 15);
    }
    assert_eq!(time.caption(4, "", "", 0.0, 0), "#4:  -  +00:00:45");
}

#[test]
fn cover_positions_stay_fixed_as_queue_grows() {
    for len in [0, 1, 7, 9, 10, usize::MAX] {
        let result = covers(len);
        assert_eq!(result.count, len.min(9));
        for (i, &x) in result.x[..result.count].iter().enumerate() {
            assert_eq!(x, -0.4_f32 + 0.9 * (i as f32 / 9.0));
        }
    }
}
