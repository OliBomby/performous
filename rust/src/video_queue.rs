//! Bounded timestamp queue matching `game/video.cc::Video::tryPop`.
use std::collections::VecDeque;

pub const VIDEO_QUEUE_CAPACITY: usize = 20;

pub trait Timestamped {
    fn timestamp(&self) -> f64;
}

/// Single producer/consumer FIFO policy. Synchronization belongs to its owner.
pub struct VideoFrameQueue<T> {
    frames: VecDeque<T>,
    read_position: f64,
    seek_asked: bool,
}

impl<T: Timestamped> VideoFrameQueue<T> {
    pub fn new() -> Self {
        Self {
            frames: VecDeque::with_capacity(VIDEO_QUEUE_CAPACITY),
            read_position: 0.0,
            seek_asked: false,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }
    pub fn is_full(&self) -> bool {
        self.frames.len() >= VIDEO_QUEUE_CAPACITY
    }
    pub fn push(&mut self, frame: T) -> Result<(), T> {
        if self.is_full() {
            Err(frame)
        } else {
            self.frames.push_back(frame);
            Ok(())
        }
    }

    /// Return the source queue's next frame and whether decoding must seek.
    pub fn try_pop(&mut self, timestamp: f64) -> Option<T> {
        self.seek_asked |= timestamp > self.read_position + 4.0 || timestamp < self.read_position;
        self.read_position = timestamp;
        if self.seek_asked {
            return None;
        }
        while self.frames.len() > 1
            && self
                .frames
                .get(1)
                .is_some_and(|frame| frame.timestamp() < timestamp)
        {
            self.frames.pop_front();
        }
        if self
            .frames
            .front()
            .is_some_and(|frame| frame.timestamp() <= timestamp)
        {
            self.frames.pop_front()
        } else {
            None
        }
    }

    /// Consume the worker's seek request, discard queued frames, and return target time.
    pub fn take_seek(&mut self) -> Option<f64> {
        if !self.seek_asked {
            return None;
        }
        self.seek_asked = false;
        self.frames.clear();
        Some(self.read_position)
    }

    pub fn seek_asked(&self) -> bool {
        self.seek_asked
    }
}

impl<T: Timestamped> Default for VideoFrameQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Debug, PartialEq)]
    struct Frame(f64);
    impl Timestamped for Frame {
        fn timestamp(&self) -> f64 {
            self.0
        }
    }
    fn queue(times: &[f64]) -> VideoFrameQueue<Frame> {
        let mut q = VideoFrameQueue::new();
        for &t in times {
            q.push(Frame(t)).unwrap();
        }
        q
    }
    #[test]
    fn strict_second_frame_edge_returns_prior_and_leaves_target() {
        let mut q = queue(&[0.0, 0.1, 0.2]);
        assert_eq!(q.try_pop(0.2), Some(Frame(0.1)));
        assert_eq!(q.len(), 1);
        assert_eq!(q.try_pop(0.2), Some(Frame(0.2)));
    }
    #[test]
    fn seek_edges_match_cpp_and_do_not_lose_stale_frames() {
        let mut q = queue(&[0.0, 1.0, 2.0]);
        assert_eq!(q.try_pop(1.0), Some(Frame(0.0)));
        assert_eq!(q.try_pop(0.9), None);
        assert_eq!(q.len(), 2);
        assert_eq!(q.take_seek(), Some(0.9));
        assert!(q.is_empty());
        let mut q = queue(&[0.0, 1.0]);
        assert_eq!(q.try_pop(4.0), Some(Frame(1.0)));
        let mut q = queue(&[0.0, 1.0]);
        assert_eq!(q.try_pop(4.01), None);
        assert_eq!(q.len(), 2);
    }
    #[test]
    fn queue_is_bounded_at_twenty() {
        let mut q = VideoFrameQueue::new();
        for t in 0..VIDEO_QUEUE_CAPACITY {
            q.push(Frame(t as f64)).unwrap();
        }
        assert!(q.is_full());
        assert_eq!(q.push(Frame(20.0)), Err(Frame(20.0)));
    }
}
