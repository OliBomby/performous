//! Dance pad lights, arrow strips and the transient judgement above each hit.
use super::ffi::{Arrow, Feedback, Icon, Layout, Step, Tail, Vertex};
use super::{ARROW_SIZE, PANELS, points};
use crate::animation::Animation;

pub struct View {
    pressed: [Animation; PANELS],
    hits: Vec<Animation>,
}

pub fn new_view() -> Box<View> {
    Box::new(View {
        pressed: std::array::from_fn(|_| Animation::new(0., 4.)),
        hits: Vec::new(),
    })
}

impl View {
    pub fn reset_hits(&mut self, count: usize) {
        self.hits.clear();
        self.hits.resize(count, Animation::new(0., 5.));
    }

    pub fn light(&mut self, panel: u32, down: bool) {
        if let Some(pad) = self.pressed.get_mut(panel as usize) {
            if down {
                pad.value.set(1.);
            } else {
                pad.target = 0.;
            }
        }
    }

    pub fn brightness(&self, panel: u32) -> f32 {
        self.pressed
            .get(panel as usize)
            .map_or(0., |v| v.get() as f32)
    }

    pub fn feedback(&mut self, step: &Step, arrow: &Arrow, scale: f32) -> Feedback {
        let Some(hit) = self.hits.get_mut(arrow.index) else {
            return Feedback::default();
        };
        if arrow.glow && hit.target == 0. {
            if step.mine {
                hit.set_rate(1.);
            }
            hit.target = 1.;
        }
        let glow = hit.get();
        let mut result = Feedback {
            glow: glow as f32,
            ..Feedback::default()
        };
        if step.mine || !step.hit {
            return result;
        }
        let (level, alpha) = if arrow.holding {
            result.label = "HOLD";
            (1., 1.)
        } else if glow > 0. {
            result.label = if step.score == 0 {
                "FAIL!"
            } else {
                rank(step.error)
            };
            (glow, 1. - glow)
        } else {
            return result;
        };
        let width = f64::from(scale) * 0.6 * f64::from(ARROW_SIZE) * (3. + level);
        result.depth = 0.5 * level as f32;
        result.alpha = alpha.sqrt() as f32;
        result.width = width as f32;
        result.height = (width / 2.) as f32;
        result
    }
}

fn rank(error: f64) -> &'static str {
    match (points(error), error < 0.) {
        (50, _) => "Perfect!",
        (40, true) => "Excellent!-",
        (40, false) => "-Excellent!",
        (30, true) => "Great!-",
        (30, false) => "-Great!",
        (20, true) => " Good!- ",
        (20, false) => " -Good! ",
        (15, true) => "  OK!-  ",
        (15, false) => "  -OK!  ",
        (10, true) => "Late!-",
        (10, false) => "-Early!",
        _ => "Way off!",
    }
}

fn vertex(x: f32, y: f32, u: f32, v: f32) -> Vertex {
    Vertex {
        position: [x, y, 0.],
        uv: [u, v],
        normal: [0.; 3],
        color: [1.; 4],
    }
}

fn pair(panel: i32, y: f32, v: f32) -> [Vertex; 2] {
    let (left, right) = if panel < 0 {
        (0., 1.)
    } else {
        (panel as f32 / 8., (panel as f32 + 1.) / 8.)
    };
    [
        vertex(-ARROW_SIZE, y, left, v),
        vertex(ARROW_SIZE, y, right, v),
    ]
}

pub fn icon(panel: i32, hold: bool) -> Icon {
    let [a, b] = pair(panel, -ARROW_SIZE, 0.);
    let [c, d] = pair(panel, ARROW_SIZE, if hold { 1. / 3. } else { 1. });
    Icon {
        vertices: [a, b, c, d],
    }
}

pub fn tail(panel: i32, arrow: &Arrow) -> Tail {
    let [a, b] = pair(panel, ARROW_SIZE, 1. / 3.);
    let [c, d] = pair(panel, arrow.middle, 2. / 3.);
    let [e, f] = pair(panel, arrow.length, 1.);
    Tail {
        vertices: [a, b, c, d, e, f],
    }
}

pub fn beat_strip(time: f64, times: &[f64], layout: &Layout, out: &mut Vec<Vertex>) {
    out.clear();
    super::visit_beats(time, times, |beat| {
        for (x, u) in [(-layout.width, 0.), (layout.width, 1.)] {
            let mut p = vertex(x, beat.y, u, beat.texture);
            p.color[3] = beat.alpha;
            p.normal[1] = 1.;
            out.push(p);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::animation::WALL;

    fn arrow() -> Arrow {
        Arrow {
            index: 0,
            x: 0.,
            y: 0.,
            kind: 1,
            middle: 0.4,
            length: 2.,
            glow: true,
            holding: false,
        }
    }

    #[test]
    fn pad_press_glow_hold_and_mine_advance_at_their_individual_rates() {
        WALL.set(0);
        let mut view = new_view();
        view.reset_hits(1);
        view.light(2, true);
        let mut note = Step {
            hit: true,
            score: 40,
            error: -0.02,
            ..Default::default()
        };
        let mut arrow = arrow();
        WALL.set(100_000_000);
        assert_eq!(view.brightness(2), 0.6);
        let feedback = view.feedback(&note, &arrow, 2.);
        assert_eq!(feedback.glow, 0.5);
        assert_eq!(feedback.label, "Excellent!-");
        assert_eq!(feedback.depth, 0.25);
        assert_eq!(feedback.alpha, 0.5f64.sqrt() as f32);
        assert_eq!(
            feedback.width,
            (2. * 0.6 * f64::from(ARROW_SIZE) * 3.5) as f32
        );
        arrow.holding = true;
        let hold = view.feedback(&note, &arrow, 2.);
        assert_eq!((hold.label, hold.depth, hold.alpha), ("HOLD", 0.5, 1.));
        view.reset_hits(1);
        note.mine = true;
        WALL.set(300_000_000);
        let mine = view.feedback(&note, &arrow, 1.);
        assert_eq!((mine.glow, mine.label), (0.2, ""));
        assert_eq!(view.brightness(2), 0.);
    }

    #[test]
    fn rank_spaces_and_minus_signs_are_part_of_the_translation_keys() {
        for (error, early, late) in [
            (0.01, "Perfect!", "Perfect!"),
            (0.02, "-Excellent!", "Excellent!-"),
            (0.04, "-Great!", "Great!-"),
            (0.05, " -Good! ", " Good!- "),
            (0.08, "  -OK!  ", "  OK!-  "),
            (0.11, "-Early!", "Late!-"),
            (0.14, "Way off!", "Way off!"),
        ] {
            assert_eq!(rank(error), early);
            assert_eq!(rank(-error), late);
        }
    }

    #[test]
    fn mine_and_hold_texture_strips_preserve_the_eight_arrow_atlas() {
        let v = icon(-1, false).vertices;
        assert_eq!(v[0].uv, [0., 0.]);
        assert_eq!(v[3].uv, [1., 1.]);
        let head = icon(9, true);
        let body = tail(9, &arrow());
        assert_eq!(head.vertices[0].uv, [1.125, 0.]);
        assert_eq!(head.vertices[2].uv, body.vertices[0].uv);
        assert_eq!(head.vertices[3].position, body.vertices[1].position);
        assert_eq!(body.vertices[5].uv, [1.25, 1.]);
        assert_eq!(body.vertices[5].position, [0.4, 2., 0.]);
    }
}
