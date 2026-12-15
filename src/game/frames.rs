//! Own the frame clock and ordering without borrowing the live Desktop.
//! Screen callbacks can change that Desktop, even during a draw or an event.
use super::ffi::{FrameHost, FrameOp, LoadStep};
use crate::profiler::ffi::Profile;
use std::pin::Pin;

struct Timer {
    start: i64,
    count: u32,
}

impl Timer {
    fn new(start: i64) -> Self {
        Self { start, count: 0 }
    }

    fn fps(&mut self, now: i64) -> u32 {
        self.count = self.count.saturating_add(1);
        if now.saturating_sub(self.start) <= 1_000_000_000 {
            return 0;
        }
        self.start = self.start.saturating_add(1_000_000_000);
        std::mem::take(&mut self.count)
    }

    fn draw(
        &mut self,
        benchmark: bool,
        profile: &mut Profile,
        mut ticks: impl FnMut() -> i64,
        mut perform: impl FnMut(FrameOp, i64) -> bool,
    ) {
        if benchmark {
            profile.checkpoint("misc", ticks());
        }
        for (op, label) in [
            (FrameOp::Draw, "draw"),
            (FrameOp::Swap, "swap"),
            (FrameOp::Prepare, "textures"),
        ] {
            if !perform(op, 0) {
                return;
            }
            if benchmark {
                if !perform(FrameOp::Sync, 0) {
                    return;
                }
                profile.checkpoint(label, ticks());
            }
        }
        if benchmark {
            let fps = self.fps(ticks());
            if fps != 0 && !perform(FrameOp::ShowFps, i64::from(fps)) {
                return;
            }
            profile.checkpoint("fpsctrl", ticks());
        } else {
            if !perform(FrameOp::WaitUntil, self.start.saturating_add(10_000_000)) {
                return;
            }
            *self = Self::new(ticks());
        }
        if perform(FrameOp::Events, 0) && benchmark {
            profile.checkpoint("events", ticks());
        }
    }
}

/// Keep the entire native session alive across callbacks. Dropping it after
/// the save releases screens and audio before their window and library.
pub(crate) fn run(mut owner: cxx::UniquePtr<FrameHost>) {
    use crate::logging::{
        self,
        ffi::{Level, System},
    };
    let mut host = owner.pin_mut();
    host.as_mut().loading(LoadStep::Samples, 0.5);
    for sample in super::samples() {
        host.as_mut().load_sample(&sample.name, &sample.filename);
    }
    host.as_mut().loading(LoadStep::Screens, 0.7);
    host.as_mut().create_screens();
    host.as_mut().activate("Intro");
    host.as_mut().loading(LoadStep::Enter, 0.8);
    host.as_mut().update_screen();
    host.as_mut().loading(LoadStep::Complete, 1.);
    host.as_mut().ready();
    let start = super::ffi::steady_ticks();
    logging::record(
        System::LOGGER,
        Level::Info,
        b"Assets loaded, entering main loop.",
    );
    run_frames(host.as_mut(), start);
    host.save();
}

fn run_frames(mut host: Pin<&mut FrameHost>, start: i64) {
    let mut timer = Timer::new(start);
    let mut profile = Profile::default();
    while !host.finished() {
        profile.previous = super::ffi::steady_ticks();
        let benchmark = host.as_mut().begin_frame();
        timer.draw(
            benchmark,
            &mut profile,
            super::ffi::steady_ticks,
            |op, arg| {
                if !host.as_mut().perform(op, arg) {
                    return false;
                }
                if op == FrameOp::Events
                    && let Err(error) = super::events::pump(host.as_mut())
                {
                    host.as_mut().frame_error(error.what());
                    return false;
                }
                true
            },
        );
        // Release the browser before writing profiler output, including
        // after a failed draw, texture update, wait or event.
        host.as_mut().end_frame();
        if benchmark {
            host.log_profile(&profile.report("mainloop"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_frames_wait_before_processing_events_and_reset_the_counter() {
        let mut timer = Timer::new(15);
        let mut calls = Vec::new();
        let mut profile = Profile::default();
        for now in [10_000_100, 20_000_200] {
            timer.draw(
                false,
                &mut profile,
                || now,
                |op, value| {
                    calls.push((op, value));
                    true
                },
            );
        }
        assert_eq!(
            calls,
            [
                (FrameOp::Draw, 0),
                (FrameOp::Swap, 0),
                (FrameOp::Prepare, 0),
                (FrameOp::WaitUntil, 10_000_015),
                (FrameOp::Events, 0),
                (FrameOp::Draw, 0),
                (FrameOp::Swap, 0),
                (FrameOp::Prepare, 0),
                (FrameOp::WaitUntil, 20_000_100),
                (FrameOp::Events, 0),
            ]
        );
        assert!(profile.checkpoints.is_empty());
        assert_eq!(timer.fps(1_020_000_200), 0);
        assert_eq!(timer.fps(1_020_000_201), 2);
        assert_eq!(timer.fps(2_020_000_201), 1);
    }

    #[test]
    fn benchmark_and_runtime_errors_keep_only_completed_checkpoints() {
        let mut timer = Timer::new(0);
        let mut profile = Profile::default();
        let mut calls = Vec::new();
        for fail in [true, false] {
            timer.draw(
                true,
                &mut profile,
                || 1_000_000_001,
                |op, value| {
                    calls.push((op, value));
                    !(fail && op == FrameOp::Swap)
                },
            );
            let expected = if fail { 2 } else { 6 };
            assert_eq!(profile.checkpoints.len(), expected);
            profile.report("mainloop");
        }
        assert_eq!(
            calls,
            [
                (FrameOp::Draw, 0),
                (FrameOp::Sync, 0),
                (FrameOp::Swap, 0),
                (FrameOp::Draw, 0),
                (FrameOp::Sync, 0),
                (FrameOp::Swap, 0),
                (FrameOp::Sync, 0),
                (FrameOp::Prepare, 0),
                (FrameOp::Sync, 0),
                (FrameOp::ShowFps, 1),
                (FrameOp::Events, 0),
            ]
        );
    }
}
