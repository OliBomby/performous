//! Each pass borrows the graphics context just for the draw. Release it before
//! an instrument, menu or screen callback can use the same window.
use super::{
    StageResult,
    ffi::{Hud, StageCanvas, VocalFrame},
};

pub enum StagePass<'a> {
    Backdrop(f64),
    Help(f32),
    Singers(VocalFrame),
    Timer(&'a Hud),
    Results,
    InstrumentMenus,
    Menu,
    Title,
}

impl StagePass<'_> {
    pub fn render(&self, canvas: StageCanvas<'_>) -> StageResult {
        let StageCanvas {
            stage,
            painter,
            window,
            chart,
            backgrounds,
            audio,
            store,
        } = canvas;
        match *self {
            Self::Backdrop(time) => stage.draw_backdrop(painter, window, backgrounds, time),
            Self::Help(alpha) => stage.draw_help(painter, window, alpha),
            Self::Singers(frame) => {
                stage.draw_voices(painter, window, &chart.vocals, store.singers(), frame)
            }
            Self::Timer(hud) => stage.draw_clock(painter, window, chart, hud),
            Self::Results => stage.draw_results(painter, window, store.scores()),
            Self::InstrumentMenus => stage.instruments.draw_menus(painter, window),
            Self::Menu => stage.paint_menu(painter, window, audio.inputs()),
            Self::Title => stage.draw_title(painter, window),
        }
    }

    // A recording host can inspect the same draw requests without a GL context.
    pub fn layer(&self) -> &'static str {
        match self {
            Self::Backdrop(_) => "backdrop",
            Self::Help(_) => "help",
            Self::Singers(_) => "singers",
            Self::Timer(_) => "timer",
            Self::Results => "results",
            Self::InstrumentMenus => "instruments",
            Self::Menu => "menu",
            Self::Title => "title",
        }
    }

    pub fn vocal_frame(&self) -> Result<VocalFrame, &'static str> {
        match self {
            Self::Singers(frame) => Ok(*frame),
            _ => Err("Expected singers"),
        }
    }

    pub fn timer_scene(&self) -> Result<super::ffi::Scene, &'static str> {
        match self {
            Self::Timer(hud) => Ok(hud.scene),
            _ => Err("Expected timer"),
        }
    }

    pub fn help_opacity(&self) -> Result<f32, &'static str> {
        match *self {
            Self::Help(alpha) => Ok(alpha),
            _ => Err("Expected help"),
        }
    }
}
