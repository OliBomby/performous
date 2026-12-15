//! Audio, lyrics, instruments and song ordering share the desktop CRT sequence.
//! Keep the precision and order of each conversion used by the game.

pub(crate) struct Sample {
    value: i32,
    maximum: i32,
}

pub(crate) fn draw() -> Sample {
    let [value, maximum] = super::ffi::random_sample();
    Sample { value, maximum }
}

pub(crate) fn index() -> i32 {
    draw().value
}

impl Sample {
    pub(crate) fn unit(&self) -> f64 {
        f64::from(self.value) / f64::from(self.maximum)
    }

    pub(crate) fn centered(&self) -> f32 {
        self.value as f32 / self.maximum as f32 - 0.5
    }

    pub(crate) fn dither(&self, length: f64) -> f64 {
        length * 0.1 * f64::from(self.value) / f64::from(self.maximum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaling_uses_the_host_range_and_the_original_precision() {
        for maximum in [32767, i32::MAX] {
            for value in [0, 157, maximum / 2, maximum] {
                let sample = Sample { value, maximum };
                assert_eq!(sample.unit(), f64::from(value) / f64::from(maximum));
                assert_eq!(sample.centered(), value as f32 / maximum as f32 - 0.5);
                let length = 512.0 / 44100.0;
                assert_eq!(
                    sample.dither(length),
                    length * 0.1 * f64::from(value) / f64::from(maximum)
                );
            }
        }
    }
}
