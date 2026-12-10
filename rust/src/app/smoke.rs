//! Exercises the desktop event loop, song browser, audio callback and play/pause on the host OS.

use std::time::{Duration, Instant};

use super::{App, Nav, Screen, Theme};

const TIMEOUT: Duration = Duration::from_secs(25);

#[derive(Clone, Copy, Debug)]
enum Stage {
    Menu,
    Browser,
    Playing,
    Paused { since: Instant, position: f64 },
    Resumed { position: f64 },
}

pub(super) struct DesktopSmoke {
    stage: Stage,
    started: Instant,
    sample: [Vec<f64>; 3],
}

impl DesktopSmoke {
    pub(super) fn new() -> Self {
        Self {
            stage: Stage::Menu,
            started: Instant::now(),
            sample: std::array::from_fn(|_| Vec::new()),
        }
    }

    pub(super) fn advance(&mut self, app: &mut App, theme: &Theme) -> Result<bool, String> {
        if self.started.elapsed() > TIMEOUT {
            return Err(format!("Desktop smoke timed out in {:?}", self.stage));
        }
        let Some(audio) = app.transport.engine.as_ref() else {
            return Err("Desktop smoke requires a working native audio output".into());
        };
        let playing = audio.is_playing();
        let position = app.transport.position();
        match self.stage {
            Stage::Menu if self.sample[0].len() >= 12 => {
                app.navigate(Nav::Start, theme);
                self.stage = Stage::Browser;
            }
            Stage::Browser if app.song().is_some() && self.sample[1].len() >= 12 => {
                app.navigate(Nav::Start, theme);
                self.stage = Stage::Playing;
            }
            Stage::Playing if app.screen == Screen::Join => {
                app.navigate(Nav::Start, theme);
            }
            Stage::Playing
                if app.screen == Screen::Perform
                    && playing
                    && position > 0.6
                    && self.sample[2].len() >= 12 =>
            {
                app.navigate(Nav::Back, theme);
                self.stage = Stage::Paused {
                    since: Instant::now(),
                    position: app.transport.position(),
                };
            }
            Stage::Paused { since, position } if since.elapsed() >= Duration::from_millis(220) => {
                if app.screen != Screen::Perform
                    || !app.transport.paused()
                    || playing
                    || (app.transport.position() - position).abs() > 0.02
                {
                    return Err("Desktop smoke: playback clock did not hold while paused".into());
                }
                app.navigate(Nav::Start, theme);
                self.stage = Stage::Resumed { position };
            }
            Stage::Resumed { position: paused }
                if app.screen == Screen::Perform && playing && position > paused + 0.35 =>
            {
                let frame_rendered = crate::desktop::render::with_framebuffer(|pixels| {
                    pixels
                        .first()
                        .is_some_and(|first| pixels.iter().any(|pixel| pixel != first))
                });
                if !frame_rendered {
                    return Err("Desktop smoke: performance framebuffer is blank".into());
                }
                self.report();
                return Ok(false);
            }
            _ => {}
        }
        Ok(true)
    }

    pub(super) fn rendered(&mut self, screen: Screen, elapsed: Duration) {
        let scene = match screen {
            Screen::Intro => 0,
            Screen::Songs => 1,
            Screen::Perform => 2,
            _ => return,
        };
        self.sample[scene].push(elapsed.as_secs_f64() * 1_000.0);
    }

    fn report(&mut self) {
        for (scene, samples) in ["menu", "songs", "performance"]
            .into_iter()
            .zip(&mut self.sample)
        {
            // Report the steady-state draw separately from the first asset-loading frame.
            let (cold, warm) = samples
                .split_first_mut()
                .expect("smoke requires rendered frames");
            warm.sort_by(f64::total_cmp);
            let median = warm[warm.len() / 2];
            let p95 = warm[(warm.len() * 95 / 100).min(warm.len() - 1)];
            println!("{scene}: first={cold:.2} ms, median={median:.2} ms, p95={p95:.2} ms");
        }
        println!("Desktop gameplay, pause and native audio clock passed");
    }
}
