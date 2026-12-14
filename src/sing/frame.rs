//! Keep the audio and song state from the end of the instrument pass until
//! the timer has been drawn. The results countdown advances during drawing.
use super::{Stage, ffi::*, timer};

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

    pub fn status(&mut self, chart: &Chart, hud: &Hud) -> Status {
        let scene = hud.scene;
        let clock = chart.timeline.clock_text(hud.timer.seconds);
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
        Status { clock, prompt }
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
        assert_eq!(
            stage.status(&chart, &stage.hud(&chart, scene)).prompt,
            Prompt::None
        );
        scene.singers = true;
        scene.instruments = true;
        assert_eq!(
            stage.status(&chart, &stage.hud(&chart, scene)).prompt,
            Prompt::None
        );
        scene.instruments = false;
        scene.playback.results = true;
        assert_eq!(
            stage.status(&chart, &stage.hud(&chart, scene)).prompt,
            Prompt::None
        );
        scene.playback.results = false;
        let hud = stage.hud(&chart, scene);
        let status = stage.status(&chart, &hud);
        assert_eq!(status.clock, "01:05");
        assert_eq!(status.prompt, Prompt::Prepare);
        assert_eq!(stage.finish_frame(&hud, false), Outcome::Grade);
        assert_eq!(
            stage.status(&chart, &stage.hud(&chart, scene)).prompt,
            Prompt::Autoplay
        );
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
