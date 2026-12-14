use performous_core::{
    devices::{
        assignment,
        ffi::{Action, Device, Route},
    },
    input::ffi::NavButton as B,
    menu::{
        ffi::{Shortcut, Style},
        settings_key,
    },
};

fn devices() -> Vec<Device> {
    vec![
        Device {
            id: 8,
            index: 17,
            name: "USB 1".into(),
            flex: "USB".into(),
            inputs: 2,
            outputs: 2,
        },
        Device {
            id: 5,
            index: 9,
            name: "Input".into(),
            flex: "Input".into(),
            inputs: 1,
            outputs: 0,
        },
        Device {
            id: 11,
            index: 6,
            name: "Output".into(),
            flex: "Output".into(),
            inputs: 0,
            outputs: 2,
        },
    ]
}

fn route(index: i32, name: &str) -> Route {
    Route {
        index,
        name: name.into(),
    }
}

#[test]
fn shared_device_uses_separate_streams_and_flexible_name() {
    let mut ui = assignment(devices(), vec!["blue".into(), "red".into()]);
    assert!(ui.load(&[route(17, "red"), route(17, "OUT"), route(17, "blue")]));
    assert_eq!(
        ui.config(),
        ["dev=\"USB\" mics=blue,red", "dev=\"USB\" out=2"]
    );
    assert!(!ui.incompatible(&ui.config()));
    assert!(ui.incompatible(&["dev=a mics=blue".into(), "dev=b mics=blue,red".into()]));
    assert!(ui.incompatible(&["dev=a out=2".into(), "dev=b out=1".into()]));
    assert!(!ui.incompatible(&["mics=blue,blue".into()]));
    assert!(ui.load(&[route(6, "OUT"), route(9, "red"), route(17, "blue")]));
    assert_eq!(
        ui.config(),
        [
            "dev=\"USB\" mics=blue",
            "dev=\"Input\" mics=red",
            "dev=\"Output\" out=2"
        ]
    );
    assert!(!ui.load(&[route(6, "OUT")]));
    assert_eq!(ui.config(), ["dev=\"Output\" out=2"]);
}

#[test]
fn unassigned_row_wraps_and_the_selected_column_controls_dimming() {
    let mut ui = assignment(devices(), vec!["blue".into()]);
    let grid = ui.grid();
    assert_eq!(grid.rows[0].label, "USB 1 (2 in, 2 out)");
    assert_eq!(grid.rows[1].label, "Input (1 in)");
    assert_eq!(grid.rows[2].label, "Output (2 out)");
    assert_eq!(grid.rows[1].alpha, 0.5);
    assert_eq!(grid.rows[2].alpha, 1.0);
    assert!(grid.channels[0].selected);
    assert_eq!(grid.channels[0].y, 0.18);
    ui.navigate(B::UP);
    assert_eq!(ui.grid().channels[0].y, ui.grid().rows[2].y);
    ui.navigate(B::DOWN);
    assert!(ui.config().is_empty());
    ui.navigate(B::DOWN);
    assert_eq!(ui.grid().channels[0].y, ui.grid().rows[0].y);
    ui.navigate(B::RIGHT);
    ui.navigate(B::RIGHT);
    assert!(ui.grid().channels[1].selected);
    assert_eq!(ui.grid().rows[1].alpha, 1.0);
    assert_eq!(ui.grid().rows[2].alpha, 0.5);
    assert_eq!(ui.navigate(B::START), Action::Save);
}

#[test]
fn device_index_boundary_matches_the_original_column_count_check() {
    let mut ui = assignment(devices(), vec![]);
    ui.navigate(B::UP);
    assert!(ui.config().is_empty());
    ui.navigate(B::DOWN);
    ui.navigate(B::DOWN);
    assert_eq!(ui.config(), ["dev=\"Input\" out=2"]);
    ui.navigate(B::DOWN);
    assert!(ui.config().is_empty());
}

#[test]
fn no_devices_and_reset_shortcuts() {
    let mut ui = assignment(Vec::new(), vec![]);
    assert_eq!(ui.navigate(B::UP), Action::Idle);
    assert_eq!(ui.navigate(B::START), Action::Idle);
    assert_eq!(ui.navigate(B::CANCEL), Action::Cancel);
    assert_eq!(ui.navigate(B::PAUSE), Action::Pause);
    let reset = settings_key(Style::Audio, 0, 21, 0x240, 0xc0);
    assert_eq!(reset.action, Shortcut::Reset);
    assert!(reset.system);
    assert_eq!(
        settings_key(Style::Audio, 0, 22, 0x40, 0xc0).action,
        Shortcut::Ignore
    );
}
