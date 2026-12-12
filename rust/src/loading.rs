//! Native loading overlay geometry for startup and song activation.

use crate::desktop::prelude::*;
use crate::theme::{Theme, rectangle};

#[derive(Clone, Debug, PartialEq)]
pub struct LoadingOverlay {
    pub status: String,
    pub progress: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
    pub alpha: f32,
}

pub fn segments(progress: f32) -> Vec<Segment> {
    let maximum = 20.0_f32;
    let half_width = 0.3_f32;
    let spacing = 0.01_f32;
    let size = (2.0 * half_width - (maximum - 1.0) * spacing) / maximum;
    let mut result = Vec::new();
    let mut index = 0.0_f32;
    while index <= progress * maximum {
        let center = -half_width + index * (size + spacing);
        let radius = size / 2.0;
        result.push(Segment {
            left: center - radius,
            right: center + radius,
            top: radius,
            bottom: -radius,
            alpha: (progress + 1.0) * 0.5,
        });
        index += 1.0;
    }
    result
}

pub fn percent(progress: f32) -> i32 {
    (progress * 100.0).round() as i32
}

pub fn draw(theme: &mut Theme, overlay: &LoadingOverlay) {
    theme.label(
        "message_text.svg",
        &format!("{} {}%", overlay.status, percent(overlay.progress)),
        Some((0.0, -0.05)),
    );
    for segment in segments(overlay.progress) {
        rectangle(
            Rect::new(
                segment.left,
                segment.bottom,
                segment.right - segment.left,
                segment.top - segment.bottom,
            ),
            Color::new(0.2, 0.7, 0.7, segment.alpha),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{percent, segments};

    #[test]
    fn component_geometry_matches_pinned_cpp_observations() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../testing/desktop-parity/menus/loading-component.json"
        ))
        .expect("pinned C++ loading component fixture is valid JSON");
        for observed in fixture["observed"].as_array().expect("observations") {
            let progress = observed["progress"].as_f64().expect("progress") as f32;
            assert_eq!(
                observed["events"][0].as_str().unwrap(),
                format!("status:Loading {}%", percent(progress))
            );
            let actual = segments(progress);
            assert_eq!(
                actual.len(),
                observed["bar_segment_count"].as_u64().unwrap() as usize
            );
            for (segment, expected) in actual.iter().zip(observed["segments"].as_array().unwrap()) {
                let vertices = expected["vertices"].as_array().unwrap();
                // C++ computes these coordinates with float literals, while
                // the fixture records their decimal serialization as f64.
                let close = |actual: f32, expected: f64| {
                    assert!(
                        (f64::from(actual) - expected).abs() <= 1.0e-7,
                        "{actual} differs from pinned C++ value {expected}"
                    );
                };
                close(segment.left, vertices[0][0].as_f64().unwrap());
                close(segment.right, vertices[1][0].as_f64().unwrap());
                close(segment.top, vertices[0][1].as_f64().unwrap());
                close(segment.bottom, vertices[2][1].as_f64().unwrap());
                close(segment.alpha, expected["alpha"].as_f64().unwrap());
            }
        }
    }
}
