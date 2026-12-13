//! Microphone buffering, pitch detection and stereo monitoring.
use std::f64::consts::{PI, TAU};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[allow(unsafe_code)]
#[cxx::bridge(namespace = "microphone")]
pub mod ffi {
    #[derive(Copy, Clone, Default)]
    struct Bin {
        real: f32,
        imag: f32,
    }
    #[derive(Clone)]
    struct Tone {
        freq: f64,
        db: f64,
        stabledb: f64,
        harmonics: [f64; 48],
        age: usize,
    }

    extern "Rust" {
        type Samples;
        fn new_samples(capacity: usize) -> Box<Samples>;
        fn available(self: &Samples) -> usize;
        fn insert(self: &Samples, data: &[f32]);
        fn read(self: &Samples, data: &mut [f32]) -> bool;
        fn pop(self: &Samples, count: usize);

        type Monitor;
        fn new_monitor(rate: f64) -> Box<Monitor>;
        fn mix(self: &mut Monitor, input: &Samples, output: &mut [f32], rate: f64);

        type Analyzer;
        fn new_analyzer(rate: f64, step: usize) -> Box<Analyzer>;
        fn process(self: &mut Analyzer, input: &Samples);
        fn peak(self: &Analyzer) -> f64;
        fn tones(self: &Analyzer) -> &[Tone];
        fn fft(self: &Analyzer) -> &[Bin];
        fn find(self: &mut Analyzer, min: f64, max: f64) -> usize;
    }
}

use ffi::{Bin, Tone};

/// Single producer and single consumer. On overflow the producer advances
/// the read cursor before overwriting old samples. Atomic samples keep this
/// safe even if a slow consumer is still copying the discarded window.
pub struct Samples {
    data: Box<[AtomicU32]>,
    read: AtomicU64,
    written: AtomicU64,
}

pub fn new_samples(capacity: usize) -> Box<Samples> {
    Box::new(Samples {
        data: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
        read: AtomicU64::new(0),
        written: AtomicU64::new(0),
    })
}

impl Samples {
    pub fn available(&self) -> usize {
        let start = self.read.load(Ordering::Acquire);
        let end = self.written.load(Ordering::Acquire);
        (end.saturating_sub(start) as usize).min(self.data.len())
    }

    pub fn insert(&self, data: &[f32]) {
        let capacity = self.data.len();
        if capacity == 0 {
            return;
        }
        let data = &data[data.len().saturating_sub(capacity)..];
        let start = self.written.load(Ordering::Relaxed);
        let end = start + data.len() as u64;
        let oldest = end.saturating_sub(capacity as u64);
        if oldest > self.read.load(Ordering::Acquire) {
            self.read.fetch_max(oldest, Ordering::AcqRel);
        }
        let mut i = (start % capacity as u64) as usize;
        for sample in data {
            self.data[i].store(sample.to_bits(), Ordering::Release);
            i += 1;
            if i == capacity {
                i = 0;
            }
        }
        self.written.store(end, Ordering::Release);
    }

    pub fn read(&self, data: &mut [f32]) -> bool {
        if data.is_empty() {
            return true;
        }
        let start = self.read.load(Ordering::Acquire);
        if self.written.load(Ordering::Acquire).saturating_sub(start) < data.len() as u64 {
            return false;
        }
        let mut i = (start % self.data.len() as u64) as usize;
        for sample in data {
            *sample = f32::from_bits(self.data[i].load(Ordering::Acquire));
            i += 1;
            if i == self.data.len() {
                i = 0;
            }
        }
        start == self.read.load(Ordering::Acquire)
    }

    pub fn pop(&self, count: usize) {
        let start = self.read.load(Ordering::Acquire);
        let end = self.written.load(Ordering::Acquire);
        if end > start {
            self.read.fetch_max(
                start.saturating_add(count as u64).min(end),
                Ordering::AcqRel,
            );
        }
    }
}

pub struct Monitor {
    rate: f64,
    factor: f64,
    pos: f64,
    pcm: [f32; 4096],
}

pub fn new_monitor(rate: f64) -> Box<Monitor> {
    Box::new(Monitor {
        rate,
        factor: 1.0,
        pos: 0.0,
        pcm: [0.0; 4096],
    })
}

fn sinc(x: f64) -> f64 {
    let v = PI * x;
    if v.abs() < 1e-10 { 1.0 } else { v.sin() / v }
}

impl Monitor {
    pub fn mix(&mut self, input: &Samples, output: &mut [f32], rate: f64) {
        let size = input.available();
        let frames = output.len() / 2;
        if frames == 0 || !rate.is_finite() || rate <= 0.0 {
            return;
        }
        let count = self.factor * (self.rate / rate) * frames as f64;
        let last = self.pos + self.factor * frames as f64;
        if last >= (self.pcm.len() - 4) as f64 || count >= (self.pcm.len() - 12) as f64 {
            return;
        }
        let required = count as usize + 13;
        if !input.read(&mut self.pcm[..required]) {
            return;
        }
        // Unread samples in the original zero-initialized scratch buffer are silence.
        let used = (last as usize + 5).min(self.pcm.len());
        if required < used {
            self.pcm[required..used].fill(0.0);
        }
        for frame in output.as_chunks_mut::<2>().0 {
            let k = self.pos as usize;
            let x = self.pos - k as f64;
            let mut s = 0.0;
            for j in 0..=4 {
                let v = x - j as f64 + 2.0;
                if v.abs() < 2.0 {
                    s += f64::from(self.pcm[k + j]) * (sinc(v) * sinc(v / 2.0));
                }
            }
            for sample in frame {
                *sample = (f64::from(*sample) + 5.0 * s) as f32;
            }
            self.pos += self.factor;
        }
        let consumed = self.pos as usize;
        self.pos -= consumed as f64;
        if size > 3000 {
            input.pop(input.available().saturating_sub(700));
            self.factor = 1.0;
        } else {
            input.pop(consumed);
            self.factor = 0.99 * self.factor + 0.01 * if size > 700 { 1.02 } else { 0.98 };
        }
    }
}

const N: usize = 1024;
const HARMONICS: usize = 48;

impl Bin {
    fn product(self, b: Self) -> Self {
        Self {
            real: self.real * b.real - self.imag * b.imag,
            imag: self.real * b.imag + self.imag * b.real,
        }
    }
}

#[derive(Clone, Copy)]
struct Peak {
    freq: f64,
    db: f64,
}

const EMPTY: Peak = Peak {
    freq: 0.0,
    db: f64::NEG_INFINITY,
};

fn strongest(peaks: &[Peak], pos: usize) -> usize {
    let mut best = pos;
    if peaks[pos - 1].db > peaks[best].db {
        best = pos - 1;
    }
    if peaks[pos + 1].db > peaks[best].db {
        best = pos + 1;
    }
    best
}

pub struct Analyzer {
    rate: f64,
    step: usize,
    peak: f64,
    old_frequency: f64,
    window: [f32; N],
    twiddles: [Bin; N],
    bins: Vec<Bin>,
    phase: [f32; N / 2 + 1],
    tones: Vec<Tone>,
    scratch: Vec<Tone>,
}

pub fn new_analyzer(rate: f64, step: usize) -> Box<Analyzer> {
    // Precompute the original single-precision recurrence, including its rounding.
    let mut twiddles = [Bin::default(); N];
    for stage in 1..=N.ilog2() {
        let width = 1 << stage;
        let (imag, real) = (-(TAU / width as f64) as f32).sin_cos();
        let mut w = Bin {
            real: 1.0,
            imag: 0.0,
        };
        for slot in &mut twiddles[width / 2..width] {
            *slot = w;
            w = w.product(Bin { real, imag });
        }
    }
    Box::new(Analyzer {
        rate,
        step: step.clamp(1, N),
        peak: 0.0,
        old_frequency: 0.0,
        window: std::array::from_fn(|i| {
            (0.53836 - 0.46164 * (TAU * i as f64 / (N - 1) as f64).cos()) as f32
        }),
        twiddles,
        bins: Vec::with_capacity(N),
        phase: [0.0; N / 2 + 1],
        tones: Vec::new(),
        scratch: Vec::new(),
    })
}

impl Analyzer {
    pub fn peak(&self) -> f64 {
        10.0 * self.peak.log10()
    }
    pub fn tones(&self) -> &[Tone] {
        &self.tones
    }
    pub fn fft(&self) -> &[Bin] {
        &self.bins
    }

    pub fn process(&mut self, input: &Samples) {
        let mut pcm = [0.0; N];
        while input.read(&mut pcm) {
            input.pop(self.step);
            for &sample in &pcm[N - self.step..] {
                let p = f64::from(sample * sample);
                self.peak = if p > self.peak { p } else { self.peak * 0.999 };
            }
            self.transform(&pcm);
            self.detect();
        }
    }

    fn transform(&mut self, pcm: &[f32; N]) {
        self.bins.resize(N, Bin::default());
        for (i, &sample) in pcm.iter().enumerate() {
            let j = i.reverse_bits() >> (usize::BITS - N.ilog2());
            self.bins[j] = Bin {
                real: sample * self.window[i],
                imag: 0.0,
            };
        }
        for stage in 1..=N.ilog2() {
            let width = 1 << stage;
            let half = width / 2;
            for block in self.bins.chunks_exact_mut(width) {
                let (low, high) = block.split_at_mut(half);
                for ((a, b), &w) in low.iter_mut().zip(high).zip(&self.twiddles[half..width]) {
                    let t = b.product(w);
                    b.real = a.real - t.real;
                    b.imag = a.imag - t.imag;
                    a.real += t.real;
                    a.imag += t.imag;
                }
            }
        }
    }

    fn detect(&mut self) {
        let bin_width = self.rate / N as f64;
        let step_rate = self.rate / self.step as f64;
        let phase_step = self.step as f64 / N as f64;
        let low = ((45.0 / bin_width) as usize).max(1);
        let high = ((5000.0 / bin_width) as usize).min(N / 2);
        let mut peaks = [EMPTY; N / 2 + 1];
        for (k, peak) in peaks.iter_mut().enumerate().take(high + 1).skip(1) {
            let b = self.bins[k];
            let magnitude = f64::from(b.real.hypot(b.imag));
            let phase = f64::from(b.imag.atan2(b.real)) / TAU;
            let delta = phase - f64::from(self.phase[k]);
            self.phase[k] = phase as f32;
            let freq = step_rate * ((k as f64 * phase_step - delta).round() + delta);
            if freq > 1.0 && magnitude > 0.0001 * N as f64 {
                *peak = Peak {
                    freq,
                    db: 20.0 * (magnitude / N as f64).log10(),
                };
            }
        }
        let mut prev = peaks[0].db;
        for k in 1..high {
            let db = peaks[k].db;
            if db > prev {
                peaks[k - 1] = EMPTY;
            }
            if db < prev {
                peaks[k] = EMPTY;
            }
            prev = db;
        }
        self.scratch.clear();
        for k in (low..high).rev() {
            if peaks[k].db < -60.0 {
                continue;
            }
            let mut divisor = 1;
            let mut best = 0;
            for div in 2..=HARMONICS.min(k / 2) {
                let freq = peaks[k].freq / div as f64;
                let mut score = 0;
                for n in 1..div.min(8) {
                    let p = peaks[strongest(&peaks, k * n / div)];
                    score -= 1;
                    if p.db < -80.0 || (p.freq / n as f64 / freq - 1.0).abs() > 0.03 {
                        continue;
                    }
                    score += if n == 1 { 6 } else { 2 };
                }
                if score > best {
                    best = score;
                    divisor = div;
                }
            }
            let fundamental = peaks[k].freq / divisor as f64;
            let mut count = 0.0;
            let mut freq = 0.0;
            let mut db = peaks[k].db;
            let mut harmonics = [f64::NEG_INFINITY; HARMONICS];
            for n in 1..=divisor {
                let i = strongest(&peaks, k * n / divisor);
                let p = peaks[i];
                if (p.freq / n as f64 / fundamental - 1.0).abs() > 0.03 {
                    continue;
                }
                if p.db > db - 10.0 {
                    db = db.max(p.db);
                    count += 1.0;
                    freq += p.freq / n as f64;
                }
                harmonics[n - 1] = p.db;
                peaks[i] = EMPTY;
            }
            if db > -40.0 - 3.0 * count {
                self.scratch.push(Tone {
                    freq: freq / count,
                    db,
                    stabledb: db,
                    harmonics,
                    age: 0,
                });
            }
        }
        self.merge();
    }

    fn merge(&mut self) {
        // A 5% frequency match is not transitive, so it cannot be passed to
        // sort_by. Merge adjacent runs, keeping equal tones in discovery order.
        let tones = &mut self.scratch;
        let mut width = 1;
        while width < tones.len() {
            for run in tones.chunks_mut(width * 2) {
                let mut right = width;
                let mut left = 0;
                while left < right && right < run.len() {
                    if lower(&run[right], &run[left]) {
                        run[left..=right].rotate_right(1);
                        right += 1;
                    }
                    left += 1;
                }
            }
            width *= 2;
        }
        let mut i = 0;
        for old in &self.tones {
            while i < tones.len() && lower(&tones[i], old) {
                i += 1;
            }
            if let Some(t) = tones.get_mut(i).filter(|t| similar(t.freq, old.freq)) {
                t.age = old.age.saturating_add(1);
                t.stabledb = 0.8 * old.stabledb + 0.2 * t.db;
                t.freq = 0.5 * old.freq + 0.5 * t.freq;
            } else if old.db > -70.0 {
                let mut fading = old.clone();
                fading.db -= 5.0;
                fading.stabledb -= 0.1;
                tones.insert(i, fading);
                i += 1;
            }
        }
        std::mem::swap(&mut self.tones, tones);
    }

    pub fn find(&mut self, min: f64, max: f64) -> usize {
        let db = self
            .tones
            .iter()
            .map(|t| t.db)
            .fold(f64::NEG_INFINITY, f64::max);
        let mut best = self.tones.len();
        let mut best_score = 0.0;
        for (i, t) in self.tones.iter().enumerate() {
            if t.db < db - 20.0 || t.freq < min || t.age < 2 {
                continue;
            }
            if t.freq > max {
                break;
            }
            let mut score = t.db - (t.freq - 300.0).abs().max(180.0) / 10.0;
            if self.old_frequency != 0.0 && similar(t.freq, self.old_frequency) {
                score += 10.0;
            }
            if best != self.tones.len() && best_score > score {
                break;
            }
            best = i;
            best_score = score;
        }
        self.old_frequency = self.tones.get(best).map_or(0.0, |t| t.freq);
        best
    }
}

fn similar(a: f64, b: f64) -> bool {
    (a / b - 1.0).abs() < 0.05
}
fn lower(a: &Tone, b: &Tone) -> bool {
    a.freq < b.freq && !similar(a.freq, b.freq)
}
