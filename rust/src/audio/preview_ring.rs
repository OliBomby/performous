//! Bounded SPSC decoded-preview ring. The consumer never waits or allocates.
//! Each seek/replacement gets a new ring; canceling this generation closes its
//! producer but leaves its published samples intact for an active/fading reader.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering},
};

pub const PREVIEW_RING_SAMPLES: usize = 4_320_256;
pub const INTERLEAVED_SAMPLE_RATE: i64 = 96_000;

struct Shared {
    slots: Box<[AtomicU32]>,
    published: AtomicI64,
    consumed: AtomicI64,
    eof: AtomicI64,
    closed: AtomicBool,
    generation: u64,
    duration: f64,
}

/// The producer is single-owner and may be moved to a decode worker.
pub struct Producer {
    shared: Arc<Shared>,
    cursor: i64,
}
/// The consumer is single-owner and suitable for the real-time callback.
pub struct Consumer {
    shared: Arc<Shared>,
    cursor: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WriteError {
    Closed,
    Backpressure,
    InvalidPosition,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadResult {
    Read,
    NotReady,
    EndOfStream,
    SeekRequired,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareResult {
    Ready,
    Buffering,
    EndOfStream,
    SeekRequired,
}

pub fn spsc_ring(capacity: usize, duration_seconds: f64, generation: u64) -> (Producer, Consumer) {
    spsc_ring_at(capacity, duration_seconds, generation, 0)
}

/// Construct a fresh decode generation whose absolute sample timeline begins
/// at `start`. Use this for a seek; do not reset a ring still held by a fading
/// consumer.
pub fn spsc_ring_at(
    capacity: usize,
    duration_seconds: f64,
    generation: u64,
    start: i64,
) -> (Producer, Consumer) {
    assert!(capacity > 1, "ring capacity must exceed one sample");
    assert!(start >= 0, "ring start must be nonnegative");
    let shared = Arc::new(Shared {
        slots: (0..capacity).map(|_| AtomicU32::new(0)).collect(),
        published: AtomicI64::new(start),
        consumed: AtomicI64::new(start),
        eof: AtomicI64::new(-1),
        closed: AtomicBool::new(false),
        generation,
        duration: duration_seconds,
    });
    (
        Producer {
            shared: shared.clone(),
            cursor: start,
        },
        Consumer {
            shared,
            cursor: start,
        },
    )
}
impl Producer {
    pub fn generation(&self) -> u64 {
        self.shared.generation
    }
    pub fn is_closed(&self) -> bool {
        self.shared.closed.load(Ordering::Acquire)
    }
    /// Source-compatible half-ring admission watermark. One admitted decoder
    /// chunk may extend beyond it, up to the actual capacity boundary.
    pub fn want_more(&self) -> bool {
        self.shared.published.load(Ordering::Relaxed)
            < self.shared.consumed.load(Ordering::Acquire) + self.shared.slots.len() as i64 / 2
    }
    /// Write one decoded interleaved chunk at its absolute sample position.
    /// Forward gaps become silence; a backward position is rejected. A full
    /// ring rejects the whole chunk, so the caller can retry after callback read.
    pub fn write(&mut self, samples: &[f32], position: i64) -> Result<(), WriteError> {
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(WriteError::Closed);
        }
        if position < self.cursor || position < self.shared.consumed.load(Ordering::Acquire) {
            return Err(WriteError::InvalidPosition);
        }
        let end = position
            .checked_add(samples.len() as i64)
            .ok_or(WriteError::InvalidPosition)?;
        let consumed = self.shared.consumed.load(Ordering::Acquire);
        if end.saturating_sub(consumed) > self.shared.slots.len() as i64 {
            return Err(WriteError::Backpressure);
        }
        let gap_end = position;
        for absolute in self.cursor..gap_end {
            self.put(absolute, 0.0);
        }
        for (offset, sample) in samples.iter().enumerate() {
            self.put(position + offset as i64, *sample);
        }
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(WriteError::Closed);
        }
        self.cursor = end;
        self.shared.published.store(end, Ordering::Release);
        Ok(())
    }
    fn put(&self, absolute: i64, sample: f32) {
        self.shared.slots[absolute.rem_euclid(self.shared.slots.len() as i64) as usize]
            .store(sample.to_bits(), Ordering::Relaxed);
    }
    /// Publish the final absolute sample boundary (`-1` means unknown).
    pub fn set_eof(&self, boundary: i64) {
        self.shared.eof.store(boundary, Ordering::Release);
    }
    /// Cancel this decode generation. Existing consumer handles retain every
    /// published slot; a replacement must use a fresh ring/generation.
    pub fn cancel(&self) {
        self.shared.closed.store(true, Ordering::Release);
    }
}
impl Consumer {
    pub fn generation(&self) -> u64 {
        self.shared.generation
    }
    pub fn cursor(&self) -> i64 {
        self.cursor
    }
    pub fn duration(&self) -> f64 {
        self.shared.duration
    }

    /// Read one stereo frame at an absolute 48 kHz frame position. Device
    /// callbacks may ask for the same frame at output rates above 48 kHz or
    /// skip frames below 48 kHz. Keep the current frame at the monotonic
    /// consumed frontier until the next frame is requested, so repeated reads
    /// cannot race with the producer wrapping over that frame.
    pub fn read_frame_at(&mut self, frame: i64) -> Result<(f32, f32), ReadResult> {
        if frame < 0 {
            return Err(ReadResult::SeekRequired);
        }
        let start = frame.checked_mul(2).ok_or(ReadResult::SeekRequired)?;
        let end = start.checked_add(2).ok_or(ReadResult::SeekRequired)?;
        if self.eof(end) {
            return Err(ReadResult::EndOfStream);
        }
        let capacity = self.shared.slots.len() as i64;
        let frontier = self.shared.consumed.load(Ordering::Acquire);
        if start < self.cursor || end > frontier + capacity {
            return Err(ReadResult::SeekRequired);
        }
        if end > self.shared.published.load(Ordering::Acquire) {
            return Err(ReadResult::NotReady);
        }
        let left = self.shared.slots[start.rem_euclid(capacity) as usize].load(Ordering::Relaxed);
        let right =
            self.shared.slots[(start + 1).rem_euclid(capacity) as usize].load(Ordering::Relaxed);
        self.cursor = start;
        self.shared.consumed.store(start, Ordering::Release);
        Ok((f32::from_bits(left), f32::from_bits(right)))
    }
    fn eof(&self, end: i64) -> bool {
        let boundary = self.shared.eof.load(Ordering::Acquire);
        (boundary >= 0 && end >= boundary)
            || end as f64 / INTERLEAVED_SAMPLE_RATE as f64 >= self.shared.duration
    }
    /// Match AudioBuffer::prepare: fake zero read can detect EOF, otherwise
    /// readiness needs strictly more than 1/16 capacity and no overrun.
    pub fn prepare(&self, position: i64) -> PrepareResult {
        if self.eof(position) {
            return PrepareResult::EndOfStream;
        }
        let read = self.shared.consumed.load(Ordering::Acquire);
        let write = self.shared.published.load(Ordering::Acquire);
        let capacity = self.shared.slots.len() as i64;
        if position < read || position >= read + capacity {
            return PrepareResult::SeekRequired;
        }
        if write > read + capacity / 16 && write <= read + capacity {
            PrepareResult::Ready
        } else {
            PrepareResult::Buffering
        }
    }
    /// Add `volume * sample` to caller-provided output. No lock, allocation,
    /// spin, or wait occurs. Negative positions preserve AudioBuffer's existing
    /// prefix behavior. An out-of-window seek returns SeekRequired and does
    /// not clear/rewrite slots; replace with a fresh generation after routing
    /// the current source through its fade-out.
    pub fn read_add(&mut self, out: &mut [f32], mut position: i64, volume: f32) -> ReadResult {
        let mut count = out.len();
        if position < 0 {
            let negative = if count as i64 + position > 0 {
                count - (count as i64 + position) as usize
            } else {
                count
            };
            out[..negative].fill(0.0);
            if negative == count {
                return ReadResult::Read;
            }
            position = 0;
            count -= negative;
        }
        let end = match position.checked_add(count as i64) {
            Some(end) => end,
            None => return ReadResult::SeekRequired,
        };
        if self.eof(end) {
            return ReadResult::EndOfStream;
        }
        let capacity = self.shared.slots.len() as i64;
        let published = self.shared.published.load(Ordering::Acquire);
        if position < self.cursor || position >= self.cursor + capacity - count as i64 {
            return ReadResult::SeekRequired;
        }
        if end > published {
            return ReadResult::NotReady;
        }
        for (i, dst) in out[..count].iter_mut().enumerate() {
            let bits = self.shared.slots[(self.cursor + i as i64).rem_euclid(capacity) as usize]
                .load(Ordering::Relaxed);
            *dst += volume * f32::from_bits(bits);
        }
        self.cursor = end;
        self.shared.consumed.store(end, Ordering::Release);
        ReadResult::Read
    }
}

impl Drop for Consumer {
    fn drop(&mut self) {
        // Keep the producer alive while the active consumer is moved into a
        // one-second fade. Dropping that retiring source then closes its ring.
        self.shared.closed.store(true, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_bits_pairs_and_gaps_survive_wrap() {
        let (mut p, mut c) = spsc_ring(8, 4.0, 3);
        let pair = [f32::from_bits(0x3f80_0001), -0.0];
        p.write(&pair, 0).unwrap();
        let mut out = [0.0; 2];
        assert_eq!(c.read_add(&mut out, 0, 1.0), ReadResult::Read);
        assert_eq!(c.shared.slots[0].load(Ordering::Relaxed), pair[0].to_bits());
        assert_eq!(c.shared.slots[1].load(Ordering::Relaxed), pair[1].to_bits());
        assert_eq!(
            out.map(f32::to_bits),
            [pair[0].to_bits(), 0.0_f32.to_bits()]
        );
        p.write(&[7.0, 8.0], 4).unwrap(); // positions 2,3 are a real gap
        let mut out = [9.0; 4];
        assert_eq!(c.read_add(&mut out, 2, 1.0), ReadResult::Read);
        assert_eq!(out, [9.0, 9.0, 16.0, 17.0]);
        p.write(&[11.0, 12.0, 13.0, 14.0], 6).unwrap();
        let mut out = [0.0; 4];
        assert_eq!(c.read_add(&mut out, 6, 1.0), ReadResult::Read);
        assert_eq!(out, [11.0, 12.0, 13.0, 14.0]);
    }
    #[test]
    fn source_readiness_strict_watermark_full_and_short_eof() {
        let cap = 64;
        let (mut p, c) = spsc_ring(cap, 20.0, 1);
        p.write(&[1.0; 4], 0).unwrap();
        assert_eq!(c.prepare(0), PrepareResult::Buffering); // equality at 1/16
        p.write(&[2.0], 4).unwrap();
        assert_eq!(c.prepare(0), PrepareResult::Ready);
        assert!(p.want_more());
        p.write(&[0.0; 27], 5).unwrap();
        assert!(!p.want_more());
        let (_, short) = spsc_ring(cap, 0.00001, 2);
        assert_eq!(short.prepare(0), PrepareResult::Buffering); // short EOF does not pass threshold
    }
    #[test]
    fn negative_silence_eof_and_short_eof_readiness() {
        let (mut p, mut c) = spsc_ring(16, 20.0, 2);
        p.write(&[3.0; 8], 0).unwrap();
        let mut out = [0.0; 6];
        assert_eq!(c.read_add(&mut out, -2, 1.0), ReadResult::Read);
        assert_eq!(out, [3.0, 3.0, 3.0, 3.0, 0.0, 0.0]);
        let before = c.cursor();
        let mut silence = [99.0; 3];
        assert_eq!(c.read_add(&mut silence, -9, 1.0), ReadResult::Read);
        assert_eq!(silence, [0.0; 3]);
        assert_eq!(c.cursor(), before);
        p.set_eof(8);
        assert_eq!(c.read_add(&mut [0.0], 8, 1.0), ReadResult::EndOfStream);
    }
    #[test]
    fn cancellation_keeps_current_generation_samples_and_rejects_writes() {
        let (mut p, mut c) = spsc_ring(8, 20.0, 40);
        p.write(&[1.0, 2.0], 0).unwrap();
        p.cancel();
        assert_eq!(p.write(&[9.0], 2), Err(WriteError::Closed));
        let (p2, c2) = spsc_ring(8, 20.0, 41);
        assert_ne!(p.generation(), p2.generation());
        let mut out = [0.0; 2];
        assert_eq!(c.read_add(&mut out, 0, 1.0), ReadResult::Read);
        assert_eq!(out, [1.0, 2.0]);
        drop(c2);
    }

    #[test]
    fn retiring_consumer_closes_producer_only_after_fade_ownership_ends() {
        let (producer, active) = spsc_ring(8, 20.0, 40);
        assert!(!producer.is_closed());
        let fading = active;
        assert!(!producer.is_closed());
        drop(fading);
        assert!(producer.is_closed());
    }
    #[test]
    fn backward_or_full_write_never_overwrites_live_slots() {
        let (mut p, mut c) = spsc_ring(8, 20.0, 1);
        p.write(&[1.0; 8], 0).unwrap();
        assert_eq!(p.write(&[9.0], 8), Err(WriteError::Backpressure));
        assert_eq!(p.write(&[9.0], 0), Err(WriteError::InvalidPosition));
        let mut out = [0.0; 7];
        assert_eq!(c.read_add(&mut out, 0, 1.0), ReadResult::Read);
        assert_eq!(out, [1.0; 7]);
    }

    #[test]
    fn frame_reads_keep_repeated_and_skipped_device_rate_positions() {
        let (mut producer, mut consumer) = spsc_ring(64, 10.0, 7);
        let samples = (0..20)
            .flat_map(|frame| [frame as f32, -(frame as f32)])
            .collect::<Vec<_>>();
        producer.write(&samples, 0).unwrap();

        // 96 kHz device output repeats each 48 kHz source frame.
        assert_eq!(consumer.read_frame_at(0), Ok((0.0, 0.0)));
        assert_eq!(consumer.read_frame_at(0), Ok((0.0, 0.0)));
        assert_eq!(consumer.read_frame_at(1), Ok((1.0, -1.0)));

        // 44.1 kHz output eventually skips a source frame as its phase advances.
        assert_eq!(consumer.read_frame_at(2), Ok((2.0, -2.0)));
        assert_eq!(consumer.read_frame_at(4), Ok((4.0, -4.0)));
        assert_eq!(consumer.read_frame_at(5), Ok((5.0, -5.0)));
    }

    #[test]
    fn frame_reads_cross_storage_wrap_without_splitting_stereo_pairs() {
        let (mut producer, mut consumer) = spsc_ring_at(8, 10.0, 9, 6);
        producer
            .write(&[3.0, -3.0, 4.0, -4.0, 5.0, -5.0, 6.0, -6.0], 6)
            .unwrap();
        assert_eq!(consumer.read_frame_at(3), Ok((3.0, -3.0)));
        assert_eq!(consumer.read_frame_at(4), Ok((4.0, -4.0)));
        assert_eq!(consumer.read_frame_at(5), Ok((5.0, -5.0)));
    }

    #[test]
    fn repeated_current_frame_remains_stable_at_full_ring_capacity() {
        let (mut producer, mut consumer) = spsc_ring(8, 10.0, 10);
        producer
            .write(&[1.0, -1.0, 2.0, -2.0, 3.0, -3.0, 4.0, -4.0], 0)
            .unwrap();
        assert_eq!(consumer.read_frame_at(0), Ok((1.0, -1.0)));
        assert_eq!(producer.write(&[9.0], 8), Err(WriteError::Backpressure));
        assert_eq!(consumer.read_frame_at(0), Ok((1.0, -1.0)));
        assert_eq!(consumer.read_frame_at(1), Ok((2.0, -2.0)));
        producer.write(&[9.0, 9.0], 8).unwrap();
        assert_eq!(consumer.read_frame_at(1), Ok((2.0, -2.0)));
    }
    #[test]
    fn readiness_above_270016_interleaved_samples_and_stems_gate_independently() {
        let (mut a, ca) = spsc_ring(PREVIEW_RING_SAMPLES, 120.0, 1);
        let (mut b, cb) = spsc_ring(PREVIEW_RING_SAMPLES, 120.0, 2);
        let n = PREVIEW_RING_SAMPLES / 16;
        a.write(&vec![1.0; n], 0).unwrap();
        assert_eq!(ca.prepare(0), PrepareResult::Buffering);
        a.write(&[1.0], n as i64).unwrap();
        assert_eq!(ca.prepare(0), PrepareResult::Ready);
        assert_eq!(cb.prepare(0), PrepareResult::Buffering);
        b.write(&vec![2.0; n + 1], 0).unwrap();
        assert_eq!(cb.prepare(0), PrepareResult::Ready);
        let mut frames = [0.0; 4];
        let mut ca = ca;
        let mut cb = cb;
        assert_eq!(ca.read_add(&mut frames, 0, 1.0), ReadResult::Read);
        assert_eq!(cb.read_add(&mut frames, 0, 1.0), ReadResult::Read);
        assert_eq!(frames, [3.0; 4]); // paired left/right interleaved sample sequence, independent stems mix
    }
}
