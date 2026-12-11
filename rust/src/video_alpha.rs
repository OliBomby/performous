//! C++ `Video::render` readiness fade, kept separate from decode scheduling.

use std::time::Instant;

/// Alpha state for the last uploaded video frame.
///
/// C++ retains the previous texture when frame upload stalls and animates its
/// alpha toward transparent. It does not hide a texture at the readiness
/// threshold. `time` is the render time after the caller applies video gap.
#[derive(Debug)]
pub(crate) struct VideoAlpha {
    value: f64,
    last_sample: Instant,
}

impl VideoAlpha {
    pub(crate) fn new() -> Self {
        Self {
            value: -0.5,
            last_sample: Instant::now(),
        }
    }

    pub(crate) fn sample(&mut self, texture_time: f64, time: f64) {
        // AnimValue::duration() clamps each wall-clock interval to [0, 1].
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64();
        self.last_sample = now;
        self.step(elapsed, texture_time, time);
    }

    pub(crate) fn opacity(&self) -> f32 {
        self.value.clamp(0.0, 1.0) as f32
    }

    pub(crate) fn step(&mut self, elapsed: f64, texture_time: f64, time: f64) -> f32 {
        let elapsed = elapsed.clamp(0.0, 1.0);
        let target = if (texture_time - time).abs() < 0.4 {
            1.2
        } else {
            -0.5
        };
        let difference = self.value - target;
        // Video's AnimValue is constructed with rate 1.5 (see game/video.cc).
        let adjustment = (1.5 * elapsed).min(difference.abs());
        if difference > 0.0 {
            self.value -= adjustment;
        } else {
            self.value += adjustment;
        }
        self.opacity()
    }
}

#[cfg(test)]
mod tests {
    use super::VideoAlpha;

    #[test]
    fn alpha_matches_pinned_cpp_frame_policy_trace() {
        // Inputs are song time + 0.1s video gap, matching the C++ render target
        // after Video::render adds its gap. Frame timestamps are the pinned
        // C++ component probe's upload observations.
        let samples = [
            (0.0, 0.0, 0.1, 0.0),
            (0.1, 0.1, 0.2, 0.1),
            (0.25, 0.2, 0.35, 0.15),
            (0.45, 0.2, 0.55, 0.2),
            (0.55, 0.2, 0.65, 0.1),
            (0.6, 0.5, 0.7, 0.05),
            (0.7, 0.6, 0.8, 0.1),
            (0.8, 0.6, 0.9, 0.1),
        ];
        let mut alpha = VideoAlpha::new();
        let actual: Vec<f32> = samples
            .into_iter()
            .map(|(_, frame_time, target_time, dt)| alpha.step(dt, frame_time, target_time))
            .collect();
        let expected = [0.0, 0.0, 0.0, 0.175, 0.025, 0.1, 0.25, 0.4];
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-6);
        }
    }

    #[test]
    fn alpha_uses_strict_threshold_and_cpp_duration_clamp() {
        let mut alpha = VideoAlpha::new();
        // At exactly 0.4 seconds the target is fade-out; the one-second cap
        // means a longer interval cannot move alpha by more than 1.5 units.
        assert_eq!(alpha.step(1.0, 0.0, 0.4), 0.0);
        assert_eq!(alpha.opacity(), 0.0);
        assert_eq!(alpha.step(5.0, 0.0, 0.0), 1.0);
    }

    #[test]
    fn alpha_starts_negative_for_each_selected_video() {
        let alpha = VideoAlpha::new();
        assert_eq!(alpha.opacity(), 0.0);
    }

    #[test]
    fn wall_clock_sampling_starts_from_the_negative_alpha() {
        let mut alpha = VideoAlpha::new();
        alpha.sample(0.0, 0.0);
        assert_eq!(alpha.opacity(), 0.0);
    }
}
