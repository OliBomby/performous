//! Frame and song loader checkpoint timings, using the desktop's steady clock.
use std::fmt::Write;

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "profiling")]
pub mod ffi {
    #[derive(Default)]
    struct Checkpoint {
        name: String,
        count: u64,
        total: f64,
        peak: f64,
    }

    #[derive(Default)]
    struct Profile {
        previous: i64,
        checkpoints: Vec<Checkpoint>,
    }

    extern "Rust" {
        fn checkpoint(self: &mut Profile, tag: &str, now: i64);
        fn report(self: &mut Profile, name: &str) -> String;
    }
}

use ffi::{Checkpoint, Profile};

impl Profile {
    pub fn checkpoint(&mut self, tag: &str, now: i64) {
        let elapsed = now.saturating_sub(self.previous) as f64 / 1e9;
        self.previous = now;
        // Two tags during a scan, six per benchmark frame. Disabled frames
        // never allocate, and repeated tags reuse their names.
        let point = match self.checkpoints.iter_mut().find(|p| p.name == tag) {
            Some(point) => point,
            None => {
                self.checkpoints.push(Checkpoint {
                    name: tag.to_owned(),
                    ..Default::default()
                });
                self.checkpoints.last_mut().unwrap()
            }
        };
        point.count += 1;
        point.total += elapsed;
        point.peak = point.peak.max(elapsed);
    }

    pub fn report(&mut self, name: &str) -> String {
        if self.checkpoints.is_empty() {
            return String::new();
        }
        // The desktop sorted the name-ordered map by decreasing total time.
        self.checkpoints.sort_unstable_by(|a, b| {
            b.total
                .total_cmp(&a.total)
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut output = format!("PROFILING {name}::: ");
        for p in self.checkpoints.drain(..) {
            let average = p.total / p.count as f64;
            write!(output, "{}: (", p.name).unwrap();
            if p.count > 1 {
                write!(output, "Samples={}x", p.count).unwrap();
            }
            write!(output, "{:.2} ms average", average * 1000.0).unwrap();
            if p.peak > 2.0 * average {
                write!(output, " Peak={:.2} ms", p.peak * 1000.0).unwrap();
            }
            output.push_str("). ");
        }
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_preserves_ties_peaks_and_clock_across_dumps() {
        let mut profile = Profile::default();
        assert!(profile.report("mainloop").is_empty());
        profile.checkpoint("swap", 1_000_000);
        profile.checkpoint("draw", 2_000_000);
        profile.checkpoint("misc", 5_333_333);
        profile.checkpoint("draw", 5_333_333);
        profile.checkpoint("draw", 5_333_333);
        assert_eq!(
            profile.report("mainloop"),
            "PROFILING mainloop::: misc: (3.33 ms average). draw: (Samples=3x0.33 ms average Peak=1.00 ms). swap: (1.00 ms average). "
        );
        profile.checkpoint("events", 5_388_888);
        assert_eq!(
            profile.report("mainloop"),
            "PROFILING mainloop::: events: (0.06 ms average). "
        );
    }
}
