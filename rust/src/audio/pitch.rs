//! Safe, allocation-bounded YIN pitch estimation for microphone frames.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchFrame {
    /// Estimated fundamental frequency in hertz.
    pub hz: f32,
    /// MIDI note number, where A4 is 69. This is fractional.
    pub note: f32,
    /// YIN periodicity confidence in the range [0, 1].
    pub confidence: f32,
    /// Root mean square level in dBFS.
    pub rms_db: f32,
}

/// Compatibility name for callers that treat a frame as an estimate.
pub type PitchEstimate = PitchFrame;

/// Estimates the dominant pitched component of a mono sample window.
/// The difference-function implementation is pure safe Rust. Use windows of
/// roughly 20–50 ms and a sample rate high enough for the desired pitch range.
pub struct PitchTracker {
    min_hz: f32,
    max_hz: f32,
    threshold: f32,
}

impl PitchTracker {
    pub fn new(min_hz: f32, max_hz: f32) -> Self {
        Self {
            min_hz: min_hz.max(1.0),
            max_hz: max_hz.max(min_hz.max(1.0)),
            threshold: 0.15,
        }
    }

    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = threshold.clamp(0.01, 0.5);
        self
    }

    pub fn process(&self, samples: &[f32], sample_rate: u32) -> Option<PitchEstimate> {
        let sr = sample_rate as f32;
        let min_tau = (sr / self.max_hz).floor().max(2.0) as usize;
        let max_tau = ((sr / self.min_hz).ceil() as usize).min(samples.len() / 2);
        if sample_rate == 0 || samples.len() < 8 || max_tau <= min_tau {
            return None;
        }
        let mean = samples
            .iter()
            .copied()
            .filter(|x| x.is_finite())
            .sum::<f32>()
            / samples.len() as f32;
        let rms = (samples
            .iter()
            .map(|x| {
                let v = if x.is_finite() { *x - mean } else { 0.0 };
                v * v
            })
            .sum::<f32>()
            / samples.len() as f32)
            .sqrt();
        if rms < 1.0e-5 {
            return None;
        }

        let mut diff = vec![0.0f32; max_tau + 1];
        for tau in 1..=max_tau {
            let mut sum = 0.0;
            for i in 0..samples.len() - tau {
                let a = if samples[i].is_finite() {
                    samples[i] - mean
                } else {
                    0.0
                };
                let b = if samples[i + tau].is_finite() {
                    samples[i + tau] - mean
                } else {
                    0.0
                };
                let d = a - b;
                sum += d * d;
            }
            diff[tau] = sum;
        }
        let mut running = 0.0;
        let mut cmnd = vec![1.0f32; max_tau + 1];
        for tau in 1..=max_tau {
            running += diff[tau];
            cmnd[tau] = if running > 0.0 {
                diff[tau] * tau as f32 / running
            } else {
                1.0
            };
        }
        let mut chosen = None;
        for tau in min_tau..=max_tau {
            if cmnd[tau] < self.threshold {
                let mut t = tau;
                while t < max_tau && cmnd[t + 1] < cmnd[t] {
                    t += 1;
                }
                chosen = Some(t);
                break;
            }
        }
        let tau = chosen.or_else(|| {
            (min_tau..=max_tau)
                .min_by(|a, b| cmnd[*a].total_cmp(&cmnd[*b]))
                .filter(|t| cmnd[*t] < 0.5)
        })?;
        // Parabolic interpolation reduces quantization error at low frequencies.
        let better_tau = if tau > 1 && tau < max_tau {
            let s0 = cmnd[tau - 1];
            let s1 = cmnd[tau];
            let s2 = cmnd[tau + 1];
            let denom = 2.0 * (2.0 * s1 - s2 - s0);
            if denom.abs() > f32::EPSILON {
                tau as f32 + (s2 - s0) / denom
            } else {
                tau as f32
            }
        } else {
            tau as f32
        };
        let frequency_hz = sr / better_tau;
        if !frequency_hz.is_finite() || frequency_hz < self.min_hz || frequency_hz > self.max_hz {
            return None;
        }
        Some(PitchFrame {
            hz: frequency_hz,
            note: 69.0 + 12.0 * (frequency_hz / 440.0).log2(),
            confidence: (1.0 - cmnd[tau]).clamp(0.0, 1.0),
            rms_db: (20.0 * rms.log10()).max(-120.0),
        })
    }

    /// Analyze one mono microphone window. Returns no frame for silence or
    /// when no stable fundamental falls inside the configured range.
    pub fn push_samples(&self, samples: &[f32], sample_rate: u32) -> Option<PitchFrame> {
        self.process(samples, sample_rate)
    }
}

pub type PitchDetector = PitchTracker;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn estimates_a440() {
        let rate = 48_000;
        let samples: Vec<f32> = (0..4096)
            .map(|i| (std::f32::consts::TAU * 440.0 * i as f32 / rate as f32).sin())
            .collect();
        let estimate = PitchTracker::new(80.0, 1000.0)
            .process(&samples, rate)
            .unwrap();
        assert!((estimate.hz - 440.0).abs() < 2.0);
        assert!(estimate.confidence > 0.8);
    }
    #[test]
    fn silence_has_no_pitch() {
        assert!(
            PitchTracker::new(80.0, 1000.0)
                .process(&vec![0.0; 2048], 48_000)
                .is_none()
        );
    }
}
