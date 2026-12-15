//! Own the frame clock and ordering without borrowing the live Desktop.
//! Screen callbacks can change that Desktop, even during a draw or an event.
use super::ffi::{FrameHost, ScreenKind};
use crate::library::Progress;
use crate::profiler::Profile;
use std::pin::Pin;

const SCREENS: [(ScreenKind, &str); 8] = [
    (ScreenKind::Intro, "Intro"),
    (ScreenKind::Songs, "Songs"),
    (ScreenKind::Sing, "Sing"),
    (ScreenKind::Practice, "Practice"),
    (ScreenKind::AudioDevices, "AudioDevices"),
    (ScreenKind::Paths, "Paths"),
    (ScreenKind::Players, "Players"),
    (ScreenKind::Playlist, "Playlist"),
];

fn update_screen(mut host: Pin<&mut FrameHost>) {
    // Take the request before calling either screen. An exit or enter
    // callback may queue a different destination for the next frame.
    let state = host.as_mut().runtime();
    let next = state.next_screen();
    if !next.present {
        return;
    }
    let current = state.current();
    if current.present {
        host.as_mut().leave_screen(current.index);
    }
    host.as_mut().runtime().entered(Default::default());
    host.as_mut().enter_screen(next.index);
    host.runtime().entered(next);
}

fn begin_frame(mut host: Pin<&mut FrameHost>, progress: &Progress) -> bool {
    let benchmark = host
        .as_mut()
        .begin_frame()
        .read("graphic/fps", crate::settings::ffi::Item::flag)
        .expect("graphic/fps");
    if progress.take_notice() {
        host.as_mut().loaded(progress.songs().count());
    }
    // A screenshot belongs to the previous frame, even when a navigation
    // request and the capture key arrived in the same event batch.
    if host.as_mut().runtime().take_screenshot() {
        let saved = host.as_mut().screenshot();
        if let Err(error) = &saved {
            use crate::logging::{
                ffi::{Level, System},
                record,
            };
            record(
                System::IMAGE,
                Level::Error,
                format!("Screenshot failed, exception={error}").as_bytes(),
            );
        }
        host.as_mut().screenshot_notice(if saved.is_ok() {
            "Screenshot taken!"
        } else {
            "Screenshot failed!"
        });
    }
    update_screen(host);
    benchmark
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FrameOp {
    Draw,
    Sync,
    Swap,
    Upload,
    Prepare,
    ShowFps(u32),
    WaitUntil(i64),
    Events,
}

fn wait_until(deadline: i64, now: i64, sleep: impl FnOnce(std::time::Duration)) {
    if deadline > now {
        sleep(std::time::Duration::from_nanos(deadline.abs_diff(now)));
    }
}

impl FrameOp {
    fn perform(self, host: Pin<&mut FrameHost>) -> Result<(), Box<dyn std::error::Error>> {
        match self {
            Self::Draw => host.draw()?,
            Self::Swap => host.swap(),
            Self::Sync => host.sync_gpu(),
            Self::Upload => crate::textures::upload_frame()?,
            Self::Prepare => host.prepare()?,
            Self::ShowFps(fps) => host.flash(&format!("{fps} FPS"))?,
            Self::WaitUntil(deadline) => {
                wait_until(deadline, super::ffi::steady_ticks(), std::thread::sleep)
            }
            Self::Events => super::events::pump(host, super::ffi::steady_ticks())?,
        }
        Ok(())
    }
}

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
        mut perform: impl FnMut(FrameOp) -> bool,
    ) {
        if benchmark {
            profile.checkpoint("misc", ticks());
        }
        for (op, label) in [
            (FrameOp::Draw, "draw"),
            (FrameOp::Swap, "swap"),
            (FrameOp::Prepare, "textures"),
        ] {
            // Upload without the browser lock, but charge both steps
            // to the original textures checkpoint.
            if op == FrameOp::Prepare && !perform(FrameOp::Upload) {
                return;
            }
            if !perform(op) {
                return;
            }
            if benchmark {
                if !perform(FrameOp::Sync) {
                    return;
                }
                profile.checkpoint(label, ticks());
            }
        }
        if benchmark {
            let fps = self.fps(ticks());
            if fps != 0 && !perform(FrameOp::ShowFps(fps)) {
                return;
            }
            profile.checkpoint("fpsctrl", ticks());
        } else {
            if !perform(FrameOp::WaitUntil(self.start.saturating_add(10_000_000))) {
                return;
            }
            *self = Self::new(ticks());
        }
        if perform(FrameOp::Events) && benchmark {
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
    host.as_mut().loading("Loading audio samples...", 0.5);
    for sample in super::samples() {
        host.as_mut().load_sample(&sample.name, &sample.filename);
    }
    host.as_mut().loading("Creating screens...", 0.7);
    for (kind, name) in SCREENS {
        let view = match kind {
            ScreenKind::Sing => host.as_mut().make_stage(),
            panel => host.as_mut().make_panel(panel),
        };
        host.as_mut()
            .runtime()
            .register_screen(name.to_owned(), view);
    }
    host.as_mut()
        .runtime()
        .activate("Intro")
        .expect("registered intro screen");
    host.as_mut().loading("Entering main menu...", 0.8);
    update_screen(host.as_mut());
    host.as_mut().loading("Loading complete!", 1.);
    host.as_mut().ready();
    let start = super::ffi::steady_ticks();
    logging::record(
        System::LOGGER,
        Level::Info,
        b"Assets loaded, entering main loop.",
    );
    // Take one independent handle so native callbacks can borrow the
    // desktop mutably without aliasing the progress object inside it.
    let progress = host.library_progress().clone();
    run_frames(host.as_mut(), start, &progress);
    let _saving = progress.lock_browser();
    host.save();
}

fn run_frames(mut host: Pin<&mut FrameHost>, start: i64, progress: &Progress) {
    let mut timer = Timer::new(start);
    let mut profile = Profile::default();
    while !host.as_mut().runtime().finished() {
        profile.begin_frame(super::ffi::steady_ticks());
        let mut drawing = Some(progress.lock_browser());
        let benchmark = begin_frame(host.as_mut(), progress);
        timer.draw(benchmark, &mut profile, super::ffi::steady_ticks, |op| {
            if op == FrameOp::Swap {
                drawing.take();
            }
            let _access =
                matches!(op, FrameOp::Prepare | FrameOp::Events).then(|| progress.lock_browser());
            if let Err(error) = op.perform(host.as_mut()) {
                use crate::logging::{
                    ffi::{Level, System},
                    record,
                };
                record(
                    System::LOGGER,
                    Level::Error,
                    format!("Caught error, exception={error}").as_bytes(),
                );
                host.as_mut()
                    .flash(&format!("ERROR: {error}"))
                    .expect("display frame error");
                return false;
            }
            true
        });
        // Release the browser before writing profiler output, including
        // after a failed draw, texture update, wait or event.
        drop(drawing);
        if benchmark {
            use crate::logging::{
                ffi::{Level, System},
                record,
            };
            record(
                System::PROFILER,
                Level::Debug,
                profile.report("mainloop").as_bytes(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_only_for_the_remaining_frame_time() {
        let mut sleeps = vec![];
        for now in [9_999_950, 10_000_000, 10_000_001] {
            wait_until(10_000_000, now, |delay| sleeps.push(delay.as_nanos()));
        }
        assert_eq!(sleeps, [50]);
    }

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
                |op| {
                    calls.push(op);
                    true
                },
            );
        }
        assert_eq!(
            calls,
            [
                FrameOp::Draw,
                FrameOp::Swap,
                FrameOp::Upload,
                FrameOp::Prepare,
                FrameOp::WaitUntil(10_000_015),
                FrameOp::Events,
                FrameOp::Draw,
                FrameOp::Swap,
                FrameOp::Upload,
                FrameOp::Prepare,
                FrameOp::WaitUntil(20_000_100),
                FrameOp::Events,
            ]
        );
        assert!(profile.checkpoint_count() == 0);
        assert_eq!(timer.fps(1_020_000_200), 0);
        assert_eq!(timer.fps(1_020_000_201), 2);
        assert_eq!(timer.fps(2_020_000_201), 1);
    }

    #[test]
    fn upload_failure_skips_prepare_wait_and_input_without_advancing_the_deadline() {
        let mut timer = Timer::new(72);
        let mut calls = Vec::new();
        timer.draw(
            false,
            &mut Profile::default(),
            || 900,
            |op| {
                calls.push(op);
                op != FrameOp::Upload
            },
        );
        assert_eq!(calls, [FrameOp::Draw, FrameOp::Swap, FrameOp::Upload]);
        assert_eq!(timer.start, 72);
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
                |op| {
                    calls.push(op);
                    !(fail && op == FrameOp::Swap)
                },
            );
            let expected = if fail { 2 } else { 6 };
            assert_eq!(profile.checkpoint_count(), expected);
            profile.report("mainloop");
        }
        assert_eq!(
            calls,
            [
                FrameOp::Draw,
                FrameOp::Sync,
                FrameOp::Swap,
                FrameOp::Draw,
                FrameOp::Sync,
                FrameOp::Swap,
                FrameOp::Sync,
                FrameOp::Upload,
                FrameOp::Prepare,
                FrameOp::Sync,
                FrameOp::ShowFps(1),
                FrameOp::Events,
            ]
        );
    }

    #[test]
    fn the_screen_registry_uses_native_names_in_construction_order() {
        let mut desktop = crate::game::desktop();
        for (kind, name) in SCREENS {
            assert!(desktop.register_screen(name.to_owned(), cxx::UniquePtr::null()));
            assert_eq!(desktop.find(name).unwrap(), usize::from(kind.repr));
        }
        assert_eq!(
            SCREENS.map(|(_, name)| name),
            [
                "Intro",
                "Songs",
                "Sing",
                "Practice",
                "AudioDevices",
                "Paths",
                "Players",
                "Playlist"
            ]
        );
    }
}
