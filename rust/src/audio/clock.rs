use std::time::{Duration, Instant};

/// A playback clock advanced only by samples actually emitted by the device.
#[derive(Debug)]
pub struct AudioClock {
    origin: Instant,
    sample_rate: u32,
    frames: u64,
}

impl AudioClock {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            origin: Instant::now(),
            sample_rate: sample_rate.max(1),
            frames: 0,
        }
    }

    pub fn reset(&mut self, position: Duration) {
        self.frames = position
            .as_secs_f64()
            .mul_add(f64::from(self.sample_rate), 0.0) as u64;
        self.origin = Instant::now();
    }

    pub fn advance(&mut self, frames: usize) {
        self.frames = self.frames.saturating_add(frames as u64);
    }

    pub fn position(&self) -> Duration {
        Duration::from_secs_f64(self.frames as f64 / f64::from(self.sample_rate))
    }

    pub fn elapsed_wall_time(&self) -> Duration {
        self.origin.elapsed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_follows_emitted_frames_and_can_seek() {
        let mut clock = AudioClock::new(48_000);
        clock.advance(24_000);
        assert_eq!(clock.position(), Duration::from_millis(500));
        clock.reset(Duration::from_secs(3));
        assert_eq!(clock.position(), Duration::from_secs(3));
    }
}
