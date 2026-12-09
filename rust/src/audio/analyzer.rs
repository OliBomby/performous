//! Microphone pitch tracking using Performous' phase-refined FFT and tone history.

use std::{collections::VecDeque, f64::consts::TAU};

const FFT_SIZE: usize = 1024;
const HOP: usize = 200;
const MAX_HARMONICS: usize = 48;
const MIN_AGE: usize = 2;

#[derive(Clone, Debug)]
pub struct Tone {
    pub frequency: f64,
    pub db: f64,
    pub stable_db: f64,
    pub harmonics: [f64; MAX_HARMONICS],
    pub age: usize,
}

impl Tone {
    pub fn stable(&self) -> bool {
        self.age >= MIN_AGE
    }

    pub fn note(&self) -> f64 {
        69.0 + 12.0 * (self.frequency / 440.0).log2()
    }
}

#[derive(Clone, Copy)]
struct Peak {
    frequency: f64,
    db: f64,
}

impl Default for Peak {
    fn default() -> Self {
        Self {
            frequency: 0.0,
            db: f64::NEG_INFINITY,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Complex {
    re: f32,
    im: f32,
}

impl Complex {
    fn multiply(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
}

pub struct Analyzer {
    sample_rate: u32,
    samples: VecDeque<f32>,
    window: [f32; FFT_SIZE],
    fft: Box<[Complex; FFT_SIZE]>,
    phase: [f32; FFT_SIZE / 2],
    peak: f64,
    tones: Vec<Tone>,
    previous_frequency: f64,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self {
            sample_rate: 0,
            samples: VecDeque::with_capacity(2 * FFT_SIZE),
            window: std::array::from_fn(|index| {
                (0.53836 - 0.46164 * (TAU * index as f64 / (FFT_SIZE - 1) as f64).cos()) as f32
            }),
            fft: Box::new([Complex::default(); FFT_SIZE]),
            phase: [0.0; FFT_SIZE / 2],
            peak: 0.0,
            tones: Vec::new(),
            previous_frequency: 0.0,
        }
    }
}

impl Analyzer {
    pub fn input(&mut self, samples: &[f32], sample_rate: u32) {
        if sample_rate == 0 {
            return;
        }
        if self.sample_rate != sample_rate {
            self.clear();
            self.sample_rate = sample_rate;
        }

        let capacity = 2 * FFT_SIZE;
        let new_samples = samples.len().min(capacity);
        let discard = (self.samples.len() + new_samples).saturating_sub(capacity);
        self.samples.drain(..discard);
        self.samples.extend(
            samples[samples.len() - new_samples..]
                .iter()
                .map(|&sample| {
                    if sample.is_finite() {
                        sample.clamp(-1.0, 1.0)
                    } else {
                        0.0
                    }
                }),
        );
    }

    pub fn clear(&mut self) {
        self.samples.clear();
        self.tones.clear();
        self.phase.fill(0.0);
        self.previous_frequency = 0.0;
        self.peak = 0.0;
    }

    pub fn process(&mut self) {
        while self.samples.len() >= FFT_SIZE {
            for sample in self.samples.iter().take(FFT_SIZE).skip(FFT_SIZE - HOP) {
                let power = f64::from(sample * sample);
                self.peak = if power > self.peak {
                    power
                } else {
                    0.999 * self.peak
                };
            }

            for (index, (&sample, &weight)) in self.samples.iter().zip(&self.window).enumerate() {
                let reversed = index.reverse_bits() >> (usize::BITS - FFT_SIZE.ilog2());
                self.fft[reversed] = Complex {
                    re: sample * weight,
                    im: 0.0,
                };
            }
            fft(&mut self.fft);
            self.samples.drain(..HOP);
            self.update_tones();
        }
    }

    pub fn peak_db(&self) -> f64 {
        10.0 * self.peak.log10()
    }

    pub fn tones(&self) -> &[Tone] {
        &self.tones
    }

    pub fn singing_tone(&mut self) -> Option<&Tone> {
        let loudest_db = self
            .tones
            .iter()
            .map(|tone| tone.db)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut best = None;
        let mut best_score = f64::NEG_INFINITY;
        for (index, tone) in self.tones.iter().enumerate() {
            if tone.frequency > 1000.0 {
                break;
            }
            if tone.db < loudest_db - 20.0 || tone.frequency < 65.0 || !tone.stable() {
                continue;
            }
            let mut score = tone.db - (tone.frequency - 300.0).abs().max(180.0) / 10.0;
            if close_frequency(tone.frequency, self.previous_frequency) {
                score += 10.0;
            }
            if best_score > score {
                break;
            }
            best_score = score;
            best = Some(index);
        }
        let tone = best.and_then(|index| self.tones.get(index));
        self.previous_frequency = tone.map_or(0.0, |tone| tone.frequency);
        tone
    }

    fn update_tones(&mut self) {
        let bin_frequency = f64::from(self.sample_rate) / FFT_SIZE as f64;
        let step_rate = f64::from(self.sample_rate) / HOP as f64;
        let phase_step = HOP as f64 / FFT_SIZE as f64;
        let first = ((45.0 / bin_frequency) as usize).max(1);
        let last = ((5000.0 / bin_frequency) as usize).min(self.phase.len() - 1);
        let mut peaks = [Peak::default(); FFT_SIZE / 2];

        for (index, peak) in peaks.iter_mut().enumerate().take(last + 1).skip(1) {
            let bin = self.fft[index];
            let magnitude = f64::from((bin.re * bin.re + bin.im * bin.im).sqrt());
            let phase = f64::from(bin.im.atan2(bin.re)) / TAU;
            let delta = phase - f64::from(self.phase[index]);
            self.phase[index] = phase as f32;
            let frequency = step_rate * ((index as f64 * phase_step - delta).round() + delta);
            if frequency > 1.0 && magnitude > FFT_SIZE as f64 * 0.0001 {
                peak.frequency = frequency;
                peak.db = 20.0 * (magnitude / FFT_SIZE as f64).log10();
            }
        }

        let mut previous_db = peaks[0].db;
        for index in 1..last {
            let db = peaks[index].db;
            if db > previous_db {
                peaks[index - 1] = Peak::default();
            } else if db < previous_db {
                peaks[index] = Peak::default();
            }
            previous_db = db;
        }

        let mut tones: Vec<_> = (first..last)
            .rev()
            .filter_map(|index| group_harmonics(&mut peaks, index))
            .collect();
        tones.sort_by(|left, right| left.frequency.total_cmp(&right.frequency));

        let mut current = 0;
        for old in self.tones.drain(..) {
            while let Some(tone) = tones.get(current) {
                if tone.frequency >= old.frequency || close_frequency(tone.frequency, old.frequency)
                {
                    break;
                }
                current += 1;
            }

            if let Some(tone) = tones
                .get_mut(current)
                .filter(|tone| close_frequency(tone.frequency, old.frequency))
            {
                tone.age = old.age.saturating_add(1);
                tone.stable_db = 0.8 * old.stable_db + 0.2 * tone.db;
                tone.frequency = 0.5 * (old.frequency + tone.frequency);
            } else if old.db > -70.0 {
                tones.insert(
                    current,
                    Tone {
                        db: old.db - 5.0,
                        stable_db: old.stable_db - 0.1,
                        ..old
                    },
                );
                current += 1;
            }
        }
        self.tones = tones;
    }
}

fn close_frequency(frequency: f64, other: f64) -> bool {
    (frequency / other - 1.0).abs() < 0.05
}

fn peak_near(peaks: &[Peak], index: usize) -> usize {
    let mut best = index;
    if peaks[index - 1].db > peaks[best].db {
        best = index - 1;
    }
    if peaks[index + 1].db > peaks[best].db {
        best = index + 1;
    }
    best
}

fn group_harmonics(peaks: &mut [Peak], index: usize) -> Option<Tone> {
    let peak = peaks[index];
    if peak.db < -60.0 {
        return None;
    }

    let mut best_divisor = 1;
    let mut best_score = 0;
    for divisor in (2..=MAX_HARMONICS).take_while(|divisor| index / divisor > 1) {
        let fundamental = peak.frequency / divisor as f64;
        let score = (1..divisor.min(8))
            .map(|harmonic| {
                let other = peaks[peak_near(peaks, index * harmonic / divisor)];
                if other.db < -80.0
                    || (other.frequency / harmonic as f64 / fundamental - 1.0).abs() > 0.03
                {
                    -1
                } else if harmonic == 1 {
                    5
                } else {
                    1
                }
            })
            .sum::<i32>();
        if score > best_score {
            best_score = score;
            best_divisor = divisor;
        }
    }

    let fundamental = peak.frequency / best_divisor as f64;
    let mut db = peak.db;
    let mut sum = 0.0;
    let mut count = 0;
    let mut harmonics = [f64::NEG_INFINITY; MAX_HARMONICS];
    for (number, harmonic) in harmonics.iter_mut().take(best_divisor).enumerate() {
        let number = number + 1;
        let matched = peak_near(peaks, index * number / best_divisor);
        let part = &mut peaks[matched];
        let frequency = part.frequency / number as f64;
        if (frequency / fundamental - 1.0).abs() <= 0.03 {
            if part.db > db - 10.0 {
                db = db.max(part.db);
                sum += frequency;
                count += 1;
            }
            *harmonic = part.db;
            *part = Peak::default();
        }
    }
    (count != 0 && db > -40.0 - 3.0 * f64::from(count)).then(|| Tone {
        frequency: sum / f64::from(count),
        stable_db: db,
        db,
        harmonics,
        age: 0,
    })
}

fn fft(data: &mut [Complex; FFT_SIZE]) {
    for power in 1..=FFT_SIZE.ilog2() {
        let size = 1 << power;
        let half = size / 2;
        let (sin, cos) = (-((TAU / size as f64) as f32)).sin_cos();
        let delta = Complex { re: cos, im: sin };
        for block in data.chunks_exact_mut(size) {
            let (left, right) = block.split_at_mut(half);
            let mut phase = Complex { re: 1.0, im: 0.0 };
            for (even, odd) in left.iter_mut().zip(right) {
                let rotated = odd.multiply(phase);
                *odd = Complex {
                    re: even.re - rotated.re,
                    im: even.im - rotated.im,
                };
                *even = Complex {
                    re: even.re + rotated.re,
                    im: even.im + rotated.im,
                };
                phase = phase.multiply(delta);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_analyzer_tone_and_singing_range_cases() {
        let rate = 48_000;
        for frequency in [
            0.0, 32.7, 36.7, 41.2, 43.7, 49.0, 55.0, 65.4, 73.4, 82.4, 110.0, 220.0, 440.0, 880.0,
            1760.0,
        ] {
            let samples: Vec<f32> = (0..8192)
                .map(|index| {
                    0.25 * (index as f32 * frequency as f32 * std::f32::consts::TAU / rate as f32)
                        .sin()
                })
                .collect();
            let mut analyzer = Analyzer::default();
            analyzer.input(&samples, rate);
            analyzer.process();
            if frequency == 0.0 {
                assert!(analyzer.tones().is_empty());
            } else {
                assert!(
                    analyzer
                        .tones()
                        .iter()
                        .any(|tone| close_frequency(tone.frequency, frequency)),
                    "{frequency} Hz: {:?}",
                    analyzer.tones()
                );
            }
            assert_eq!(
                analyzer.singing_tone().is_some(),
                (65.0..=1000.0).contains(&frequency),
                "{frequency} Hz"
            );
        }
    }
}
