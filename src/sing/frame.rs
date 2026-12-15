//! Keep the audio and song state from the end of the instrument pass until
//! the timer has been drawn. The results countdown advances during drawing.
use super::{Stage, advance, ffi::*, select_menu, timer};
use std::pin::Pin;

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Continue,
    Playlist,
    Advance,
    Fade,
    Draw,
    Grade,
}

/// The score window appears one frame after grading. A screen transition
/// skips all overlays, including the automatic selection of vocal parts.
pub fn finish_stage(mut host: Pin<&mut StageHost>, hud: &Hud) -> Result<(), cxx::Exception> {
    let empty = hud.scene.playback.results && host.empty_results()?;
    let outcome = host.as_mut().runtime().finish_frame(hud, empty);
    match outcome {
        Outcome::Continue => {}
        Outcome::Playlist => return host.activate("Playlist"),
        Outcome::Advance => return advance(host),
        Outcome::Fade | Outcome::Draw => {
            if outcome == Outcome::Fade {
                host.output().fade_out(crate::playback::MIX_RATE.into(), 1.);
            }
            host.as_mut().draw_results()?;
        }
        Outcome::Grade => {
            let seconds = host.results_timeout()?;
            host.as_mut().runtime().arm_results(seconds);
            host.as_mut().grade()?;
        }
    }

    host.as_mut().draw_instrument_menus()?;
    if host.as_mut().runtime().menu_open() {
        host.as_mut().draw_stage_menu()?;
    }
    if host.as_mut().runtime().start_default() {
        select_menu(host.as_mut(), false)?;
    }
    host.draw_title()
}

pub fn place_hud(progress: &mut Layout, timer: &mut Layout, song: &mut Layout) {
    progress.fixed_width(0.4).left_at(-0.5).screen_top(0.);
    timer.screen_top(0.5 * progress.height);
    song.screen_bottom(-0.01);
}

impl Stage {
    pub fn hud(&self, chart: &Chart, scene: Scene) -> Hud {
        let playback = scene.playback;
        Hud {
            phase: self.phase(playback.time, playback.menu),
            timer: timer(playback.time, scene.length),
            controllers: chart.has_controllers(),
            scene,
        }
    }

    pub fn set_prompts(&mut self, prompts: Prompts) {
        self.prompts = prompts;
    }

    pub fn song_label(&self) -> &[u8] {
        self.song_info.as_bytes()
    }

    pub fn timer_label(&self) -> &[u8] {
        self.clock.as_bytes()
    }

    pub fn prepare_labels(&mut self, chart: &Chart, hud: &Hud) {
        let scene = hud.scene;
        chart
            .timeline
            .write_clock(hud.timer.seconds, &mut self.clock);
        let prompt = if scene.singers && !scene.instruments && !scene.playback.results {
            self.prompt(
                hud.phase,
                scene.karaoke,
                scene.playback.autoplay,
                scene.microphones,
            )
        } else {
            Prompt::None
        };
        self.clock.push_str(match prompt {
            Prompt::Skip => &self.prompts.skip,
            Prompt::Autoplay => &self.prompts.autoplay,
            Prompt::Grading => &self.prompts.grading,
            Prompt::Prepare => &self.prompts.prepare,
            Prompt::Choose => &self.prompts.choose,
            _ => "",
        });
        self.song_info.clear();
        self.song_info.push_str(&chart.info.artist);
        self.song_info.push_str(" - ");
        self.song_info.push_str(&chart.info.title);
    }

    pub fn finish_frame(&mut self, hud: &Hud, empty: bool) -> Outcome {
        let scene = hud.scene;
        let grading = Grading {
            karaoke: scene.karaoke,
            controllers: hud.controllers,
            has_tracks: hud.controllers,
            length: scene.length,
            empty,
            timeout: scene.playback.results && self.results_expired(),
        };
        self.outcome(scene.playback, grading, hud.phase)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{animation::WALL, library::empty_chart};

    #[test]
    fn only_a_visible_singer_prompt_advances_the_autoplay_cycle() {
        WALL.set(0);
        let chart = empty_chart(0);
        let mut stage = Stage::default();
        stage.set_notes(vec![]);
        let mut scene = Scene {
            playback: Playback {
                playing: true,
                autoplay: true,
                time: 65.9,
                ..Default::default()
            },
            length: 68.,
            ..Default::default()
        };
        WALL.set(10_000_000_000);
        stage.prepare_labels(&chart, &stage.hud(&chart, scene));
        assert_eq!(stage.timer_label(), b"01:05");
        scene.singers = true;
        scene.instruments = true;
        stage.prepare_labels(&chart, &stage.hud(&chart, scene));
        assert_eq!(stage.timer_label(), b"01:05");
        scene.instruments = false;
        scene.playback.results = true;
        stage.prepare_labels(&chart, &stage.hud(&chart, scene));
        assert_eq!(stage.timer_label(), b"01:05");
        scene.playback.results = false;
        let hud = stage.hud(&chart, scene);
        stage.set_prompts(Prompts {
            prepare: "   Prepare!".into(),
            autoplay: "   Auto".into(),
            ..Default::default()
        });
        stage.prepare_labels(&chart, &hud);
        assert_eq!(stage.timer_label(), b"01:05   Prepare!");
        assert_eq!(stage.finish_frame(&hud, false), Outcome::Grade);
        stage.prepare_labels(&chart, &stage.hud(&chart, scene));
        assert_eq!(stage.timer_label(), b"01:05   Auto");
    }

    #[test]
    fn hud_uses_the_bar_height_and_updates_labels_after_reload() {
        use crate::textures::{ffi::Anchor, layout};
        let mut stage = Stage::default();
        let mut chart = empty_chart(0);
        chart.info.artist = "Björk".into();
        chart.info.title = "星".into();
        stage.prepare_labels(&chart, &stage.hud(&chart, Scene::default()));
        assert_eq!(stage.song_label(), "Björk - 星".as_bytes());
        let storage = stage.song_label().as_ptr();
        chart.info.title.clear();
        stage.prepare_labels(&chart, &stage.hud(&chart, Scene::default()));
        assert_eq!(stage.song_label(), "Björk - ".as_bytes());
        assert_eq!(stage.song_label().as_ptr(), storage);
        let mut progress = layout(2.);
        let mut timer = layout(3.);
        let mut song = layout(4.);
        place_hud(&mut progress, &mut timer, &mut song);
        assert_eq!(
            (progress.x, progress.y, progress.width, progress.height),
            (-0.5, 0., 0.4, 0.2)
        );
        assert_eq!(
            (progress.screen, progress.horizontal),
            (Anchor::Start, Anchor::Start)
        );
        assert_eq!((timer.screen, timer.y), (Anchor::Start, 0.1));
        assert_eq!((song.screen, song.y), (Anchor::End, -0.01));
    }

    #[test]
    fn results_timeout_can_expire_during_the_timer_draw() {
        WALL.set(0);
        let chart = empty_chart(0);
        let mut stage = Stage::default();
        stage.arm_results(1);
        let scene = Scene {
            playback: Playback {
                playing: true,
                results: true,
                ..Default::default()
            },
            length: f64::NAN,
            ..Default::default()
        };
        let hud = stage.hud(&chart, scene);
        assert!(!hud.timer.ready);
        assert_eq!(stage.finish_frame(&hud, false), Outcome::Draw);
        WALL.set(1_000_000_000);
        assert_eq!(stage.finish_frame(&hud, false), Outcome::Fade);
        assert_eq!(stage.finish_frame(&hud, false), Outcome::Draw);
    }
}
