//! Desktop views live for the session. A screen may request a transition
//! while drawing or handling input. Only its own state is borrowed mutably.
use super::{Action, Desktop, ffi::*};
use crate::{
    graph::AssetResult,
    menu::{PanelScreen, panel_screen},
    sing,
};
use cxx::UniquePtr;
use std::pin::Pin;

pub(super) enum View {
    Panel {
        screen: Box<PanelScreen>,
        host: UniquePtr<PanelHost>,
    },
    Stage {
        stage: Box<sing::Stage>,
        host: UniquePtr<StageHost>,
    },
}

impl View {
    pub(super) fn create(
        mut desktop: Pin<&mut FrameHost>,
        kind: ScreenKind,
    ) -> AssetResult<Option<Self>> {
        if kind == ScreenKind::Sing {
            let host = desktop.as_mut().make_stage();
            return Ok((!host.is_null()).then(|| Self::Stage {
                stage: sing::stage(),
                host,
            }));
        }
        let host = desktop.make_panel(kind);
        let Some(resources) = host.as_ref() else {
            return Ok(None);
        };
        let screen = panel_screen(kind, resources.painter())?;
        Ok(Some(Self::Panel { screen, host }))
    }

    fn enter(&mut self, reload: bool) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } if reload => {
                host.pin_mut().update(stage, &sing::StageUpdate::Graphics)?;
                Ok(())
            }
            Self::Stage { stage, host } => sing::load_stage(stage, host.pin_mut()),
            Self::Panel { screen, host } => {
                let setup = host.pin_mut().panel_setup();
                screen.enter(
                    setup.host,
                    setup.painter,
                    setup.discovery,
                    setup.labels,
                    reload,
                )
            }
        }
    }

    fn leave(&mut self) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } => sing::leave_stage(stage, host.pin_mut()),
            Self::Panel { screen, host } => screen.leave(host.pin_mut()),
        }
    }

    fn prepare(&mut self) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } => Ok(sing::prepare_stage(stage, host.pin_mut())?),
            Self::Panel { screen, host } => screen.prepare(host.audio(), host.painter()),
        }
    }

    fn draw(&mut self) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } => sing::render_stage(stage, host.pin_mut()),
            Self::Panel { screen, host } => {
                let frame = host.pin_mut().panel_frame();
                screen.draw(frame.host, frame.painter, frame.window, frame.backgrounds)
            }
        }
    }

    fn input(&mut self, event: &ScreenInput<'_>) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } => sing::stage_input(stage, host.pin_mut(), event),
            Self::Panel { screen, host } => screen.key(host.pin_mut(), event),
        }
    }

    fn navigate(&mut self, event: &Action) -> AssetResult<()> {
        match self {
            Self::Stage { stage, host } => sing::stage_event(stage, host.pin_mut(), event),
            Self::Panel { screen, host } => screen.navigate(host.pin_mut(), event),
        }
    }
}

impl Desktop {
    fn dispatch(
        &self,
        index: Option<usize>,
        call: impl FnOnce(&mut View) -> AssetResult<()>,
    ) -> AssetResult<()> {
        let Some(view) = index
            .and_then(|i| self.screen(i))
            .and_then(|screen| screen.view.as_ref())
        else {
            return Ok(());
        };
        let mut view = view.try_borrow_mut()?;
        call(&mut view)
    }

    pub fn enter_screen(&self, index: usize) -> AssetResult<()> {
        self.dispatch(Some(index), |view| view.enter(false))
    }

    pub fn leave_screen(&self, index: usize) -> AssetResult<()> {
        self.dispatch(Some(index), View::leave)
    }

    pub fn close_screen(&self) -> AssetResult<()> {
        self.dispatch(self.active.get(), View::leave)
    }

    pub fn reload_screen(&self) -> AssetResult<()> {
        self.dispatch(self.active.get(), |view| view.enter(true))
    }

    pub fn prepare(&self) -> AssetResult<()> {
        self.dispatch(self.active.get(), View::prepare)
    }

    pub fn draw(&self) -> AssetResult<()> {
        self.dispatch(self.active.get(), View::draw)
    }

    pub fn is_intro(&self) -> bool {
        self.current_screen()
            .and_then(|slot| slot.view.as_ref())
            .and_then(|view| view.try_borrow().ok())
            .is_some_and(|view| matches!(&*view,View::Panel {screen,..} if screen.is_intro()))
    }

    pub fn input(&self, event: &ScreenInput<'_>) -> AssetResult<()> {
        self.dispatch(self.active.get(), |view| view.input(event))
    }

    pub fn navigate(&self, event: &Action) -> AssetResult<()> {
        self.dispatch(self.active.get(), |view| view.navigate(event))
    }
}
