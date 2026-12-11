//! Persistent lyric sentence state used by the singing view.
//!
//! This follows `LyricRow`/`LayoutSinger::draw` in the pinned C++ source. The
//! queue is updated from chart time, while animation values use wall time.

use std::collections::VecDeque;

/// The small part of a chart note needed to build lyric rows.
pub trait LyricNote {
    fn lyric_begin(&self) -> f64;
    fn lyric_end(&self) -> f64;
    fn lyric_is_sleep(&self) -> bool;
}

#[derive(Clone, Copy, Debug, Default)]
struct AnimValue {
    value: f64,
    target: f64,
    rate: f64,
    last_sample: f64,
}

impl AnimValue {
    fn new(value: f64, rate: f64, wall_time: f64) -> Self {
        Self {
            value,
            target: value,
            rate,
            last_sample: wall_time,
        }
    }

    fn sample(&mut self, wall_time: f64) -> f64 {
        let duration = (wall_time - self.last_sample).clamp(0.0, 1.0);
        self.last_sample = wall_time;
        let diff = self.value - self.target;
        let adjustment = (self.rate * duration).min(diff.abs());
        if diff > 0.0 {
            self.value -= adjustment;
        } else {
            self.value += adjustment;
        }
        self.value
    }

    fn move_by(&mut self, difference: f64) {
        self.value += difference;
    }
}

#[derive(Clone, Debug)]
struct Row {
    note_start: usize,
    note_end: usize,
    last_note_end: f64,
    spacing: AnimValue,
    fade: AnimValue,
}

/// Read-only state needed to render one queued lyric row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LyricRowView {
    pub note_start: usize,
    pub note_end: usize,
    pub opacity: f32,
    pub extra_spacing: f32,
}

/// Per-singer equivalent of C++ `LayoutSinger`'s lyric iterator and deque.
#[derive(Clone, Debug, Default)]
pub struct LyricLifecycle {
    cursor: usize,
    rows: VecDeque<Row>,
    visible_rows: Vec<LyricRowView>,
}

impl LyricLifecycle {
    /// Clear the queue and rewind to the start, as `LayoutSinger::reset` does.
    pub fn reset(&mut self) {
        self.cursor = 0;
        self.rows.clear();
        self.visible_rows.clear();
    }

    /// Advance the sentence queue using chart time and C++ `AnimValue` wall time.
    /// Pausing hides lyrics in the source and therefore skips both queue changes
    /// and animation sampling; the first resumed sample includes paused wall time.
    pub fn advance<N: LyricNote>(
        &mut self,
        notes: &[N],
        chart_time: f64,
        wall_time: f64,
        paused: bool,
    ) {
        if paused {
            return;
        }

        loop {
            let mut dirty = false;
            if self
                .rows
                .front()
                .is_some_and(|row| chart_time > row.last_note_end)
            {
                if self.rows.len() > 1 {
                    let spacing = self
                        .rows
                        .front_mut()
                        .map_or(0.0, |row| row.spacing.sample(wall_time));
                    if let Some(next) = self.rows.get_mut(1) {
                        next.spacing.move_by(spacing + 1.0);
                    }
                }
                self.rows.pop_front();
                dirty = true;
            }
            if !dirty
                && self.cursor < notes.len()
                && notes[self.cursor].lyric_begin() < chart_time + 4.0
            {
                let note_start = self.cursor;
                while self.cursor < notes.len() && !notes[self.cursor].lyric_is_sleep() {
                    self.cursor += 1;
                }
                let note_end = self.cursor;
                if self.cursor < notes.len() {
                    self.cursor += 1;
                }
                assert_ne!(note_start, note_end, "Empty sentence");
                let last_note_end = notes[note_end - 1].lyric_end();
                self.rows.push_back(Row {
                    note_start,
                    note_end,
                    last_note_end,
                    spacing: AnimValue::new(0.0, 2.0, wall_time),
                    fade: AnimValue {
                        target: 1.0,
                        ..AnimValue::new(0.0, 0.6, wall_time)
                    },
                });
                dirty = true;
            }
            if !dirty {
                break;
            }
        }

        self.visible_rows.clear();
        for (index, row) in self.rows.iter_mut().enumerate() {
            // C++ samples spacing for every queued row, but fade only for the
            // two rows that are actually drawn.
            let extra_spacing = row.spacing.sample(wall_time) as f32;
            let opacity = if index < 2 {
                row.fade.sample(wall_time) as f32
            } else {
                1.0
            };
            self.visible_rows.push(LyricRowView {
                note_start: row.note_start,
                note_end: row.note_end,
                opacity,
                extra_spacing,
            });
        }
    }

    pub fn rows(&self) -> &[LyricRowView] {
        &self.visible_rows
    }
}

#[cfg(test)]
mod tests {
    use super::{LyricLifecycle, LyricNote};

    struct Note {
        begin: f64,
        end: f64,
        sleep: bool,
    }

    impl LyricNote for Note {
        fn lyric_begin(&self) -> f64 {
            self.begin
        }

        fn lyric_end(&self) -> f64 {
            self.end
        }

        fn lyric_is_sleep(&self) -> bool {
            self.sleep
        }
    }

    fn notes() -> [Note; 4] {
        [
            Note {
                begin: 0.1,
                end: 2.0,
                sleep: false,
            },
            Note {
                begin: 2.0,
                end: 2.0,
                sleep: true,
            },
            Note {
                begin: 2.1,
                end: 4.0,
                sleep: false,
            },
            Note {
                begin: 4.0,
                end: 4.0,
                sleep: true,
            },
        ]
    }

    #[test]
    fn fade_rate_and_expiry_match_the_source_row() {
        let notes = notes();
        let mut lifecycle = LyricLifecycle::default();
        for (time, expected) in [(0.0, 0.0), (0.15, 0.09), (1.0, 0.6), (1.667, 1.0)] {
            lifecycle.advance(&notes, time, time, false);
            assert!((lifecycle.rows()[0].opacity - expected).abs() < 0.00001);
        }
        lifecycle.advance(&notes, 2.0, 2.0, false);
        assert_eq!(lifecycle.rows()[0].note_start, 0);
        lifecycle.advance(&notes, 2.001, 2.0, false);
        assert_eq!(lifecycle.rows()[0].note_start, 2);
    }

    #[test]
    fn removed_row_moves_the_next_row_up_over_half_a_second() {
        let notes = notes();
        let mut lifecycle = LyricLifecycle::default();
        lifecycle.advance(&notes, 0.0, 0.0, false);
        lifecycle.advance(&notes, 2.001, 0.0, false);
        assert_eq!(lifecycle.rows()[0].extra_spacing, 1.0);
        lifecycle.advance(&notes, 2.001, 0.25, false);
        assert_eq!(lifecycle.rows()[0].extra_spacing, 0.5);
        lifecycle.advance(&notes, 2.001, 0.5, false);
        assert_eq!(lifecycle.rows()[0].extra_spacing, 0.0);
    }

    #[test]
    fn pause_skips_sampling_and_animvalue_clamps_each_wall_delta() {
        let notes = notes();
        let mut lifecycle = LyricLifecycle::default();
        lifecycle.advance(&notes, 0.0, 0.0, false);
        lifecycle.advance(&notes, 0.0, 10.0, true);
        assert_eq!(lifecycle.rows()[0].opacity, 0.0);
        lifecycle.advance(&notes, 0.0, 10.0, false);
        assert_eq!(lifecycle.rows()[0].opacity, 0.6);
    }

    #[test]
    fn reset_rewinds_queue_and_cursor() {
        let notes = notes();
        let mut lifecycle = LyricLifecycle::default();
        lifecycle.advance(&notes, 0.0, 0.0, false);
        lifecycle.reset();
        assert!(lifecycle.rows().is_empty());
        lifecycle.advance(&notes, 0.0, 1.0, false);
        assert_eq!(lifecycle.rows()[0].note_start, 0);
        assert_eq!(lifecycle.rows()[0].opacity, 0.0);
    }

    #[test]
    fn queue_uses_strict_four_second_horizon_and_prefetched_fade_age() {
        let notes = [
            Note {
                begin: 0.1,
                end: 0.2,
                sleep: false,
            },
            Note {
                begin: 0.2,
                end: 0.2,
                sleep: true,
            },
            Note {
                begin: 0.3,
                end: 0.4,
                sleep: false,
            },
            Note {
                begin: 0.4,
                end: 0.4,
                sleep: true,
            },
            Note {
                begin: 0.5,
                end: 2.5,
                sleep: false,
            },
            Note {
                begin: 2.5,
                end: 2.5,
                sleep: true,
            },
            Note {
                begin: 4.0,
                end: 4.1,
                sleep: false,
            },
            Note {
                begin: 4.1,
                end: 4.1,
                sleep: true,
            },
        ];
        let mut lifecycle = LyricLifecycle::default();
        lifecycle.advance(&notes, 0.0, 0.0, false);
        assert_eq!(lifecycle.rows().len(), 3);
        lifecycle.advance(&notes, 0.201, 0.201, false);
        assert_eq!(lifecycle.rows()[0].note_start, 2);
        assert!((lifecycle.rows()[1].opacity - 0.1206).abs() < 0.00001);
        assert_eq!(lifecycle.rows().len(), 3);

        let threshold_notes = [
            Note {
                begin: 0.1,
                end: 1.0,
                sleep: false,
            },
            Note {
                begin: 1.0,
                end: 1.0,
                sleep: true,
            },
            Note {
                begin: 4.0,
                end: 5.0,
                sleep: false,
            },
            Note {
                begin: 5.0,
                end: 5.0,
                sleep: true,
            },
        ];
        let mut threshold = LyricLifecycle::default();
        threshold.advance(&threshold_notes, 0.0, 0.0, false);
        assert_eq!(threshold.rows().len(), 1);
        threshold.advance(&threshold_notes, 0.001, 0.001, false);
        assert_eq!(threshold.rows().len(), 2);
    }
}
