use performous_core::graph::{
    self,
    ffi::{Note, Pitch},
};

#[test]
fn dynamic_zoom_has_two_distinct_horizons() {
    let notes = [
        Note {
            begin: 5.0,
            pitch: 40.0,
            ..Default::default()
        },
        Note {
            begin: 6.0,
            pitch: 0.0,
            sleep: true,
            ..Default::default()
        },
        Note {
            begin: 13.0,
            pitch: 44.0,
            ..Default::default()
        },
        Note {
            begin: 14.0,
            pitch: 60.0,
            ..Default::default()
        },
        Note {
            begin: 20.0,
            pitch: 90.0,
            ..Default::default()
        },
    ];
    let r = graph::scale(&notes, 40.0, 90.0, 5.0, true);
    assert_eq!((r.min1, r.max1, r.min2, r.max2), (40., 60., 40., 44.));
    let r = graph::scale(&notes, 40.0, 90.0, 5.0, false);
    assert_eq!((r.min1, r.max1, r.min2, r.max2), (40., 90., 40., 90.));
}

#[test]
fn caps_crop_on_short_notes_and_interpolate_on_slides() {
    let view = graph::project(0., 60., 42., 0.5, 0., 0.);
    let mut n = Note {
        begin: 0.,
        end: 0.,
        pitch: 54.,
        previous: 48.,
        sleep: false,
    };
    let short = view.bar(&n, 1.0).vertices;
    assert_eq!(short[2].x, short[4].x);
    assert_eq!((short[2].u, short[4].u), (0.25, 0.75));
    n.end = 1.0;
    let slide = view.bar(&n, 1.0).vertices;
    assert_eq!((slide[2].u, slide[4].u), (0.5, 0.5));
    assert!(slide[0].y > slide[2].y && slide[2].y > slide[4].y && slide[4].y > slide[6].y);
    let star = view.star(&n, 0.0, false);
    assert_eq!(star.zoom, 0.03125);
    assert_eq!(star.rotation, 0.0);
}

#[test]
fn held_pitch_after_last_note_uses_last_valid_pitch() {
    let view = graph::project(0.06, 72., 60., 0.5, 0., 0.);
    let notes = [
        Note {
            begin: 0.,
            end: 0.01,
            pitch: 69.,
            previous: 69.,
            sleep: false,
        },
        Note {
            begin: 0.01,
            end: 0.01,
            sleep: true,
            ..Default::default()
        },
    ];
    let mut pitch = [Pitch {
        frequency: 440.,
        db: -20.,
    }; 6];
    pitch[2].frequency = f64::NAN;
    let mut vertices = Vec::new();
    view.wave(&notes, &pitch, 440., 0.5, &mut vertices);
    assert_eq!(vertices.len(), 8);
    assert_eq!(vertices[3].v, 0.5);
    assert_eq!(vertices[0].y, vertices[3].y);
    assert!(vertices.iter().all(|v| v.x.is_finite() && v.y.is_finite()));
    view.wave(&[], &pitch, 440., 0.5, &mut vertices);
    assert!(vertices.is_empty());
}

#[test]
fn css_alpha_is_linear_and_bad_names_use_the_original_fallback() {
    let c = graph::color("#80000080");
    assert_eq!(c.channels[0], 0.21586053);
    assert_eq!(c.channels[3], 128.0 / 255.0);
    assert_eq!(graph::color("none").channels, [0.; 4]);
    assert!(!graph::color("White").known);
    assert_eq!(graph::color("White").channels, [1., 0., 1., 1.]);
}
