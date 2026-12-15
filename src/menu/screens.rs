//! Practice, device, folder and player screens retain their own state
//! between visits. A graphics reload must leave practice playback running.
use super::{
    ffi::{
        Discovery, Labels, Navigation, Painter, PanelHost, ScreenInput, ScreenKind, Session, Window,
    },
    folders::{FolderPicker, folder_picker},
    paths_key,
};
use crate::{
    audio::{PracticePanel, practice_panel},
    devices::{DeviceScreen, device_screen},
    graph::AssetResult,
    profiles::PlayerScreen,
};
use std::pin::Pin;

pub enum PanelScreen {
    Practice(Box<PracticePanel>),
    Audio(Box<DeviceScreen>),
    Folders(Box<FolderPicker>),
    Players(PlayerScreen),
}

pub fn panel_screen(kind: ScreenKind, painter: &Painter) -> AssetResult<Box<PanelScreen>> {
    Ok(Box::new(match kind {
        ScreenKind::Practice => PanelScreen::Practice(practice_panel()),
        ScreenKind::AudioDevices => PanelScreen::Audio(device_screen(painter)?),
        ScreenKind::Players => PanelScreen::Players(PlayerScreen::new()),
        ScreenKind::Paths => PanelScreen::Folders(folder_picker()),
        _ => return Err("Unexpected panel screen".into()),
    }))
}

impl PanelScreen {
    pub fn enter(
        &mut self,
        mut host: Pin<&mut PanelHost>,
        painter: &Painter,
        discovery: &Discovery,
        labels: &Labels,
        reload: bool,
    ) -> AssetResult<()> {
        if reload {
            if let Self::Practice(panel) = self {
                return panel.reload(painter);
            }
            self.leave(host.as_mut())?;
        }
        match self {
            Self::Practice(panel) => {
                let access = host.practice_access();
                panel.start(access.audio, painter, access.router)
            }
            Self::Players(players) => players.enter(host.entry_host(), painter),
            Self::Audio(screen) => screen.open(painter, host.devices_panel(), discovery, labels),
            Self::Folders(picker) => picker.open(painter, host.options()),
        }
    }

    pub fn leave(&mut self, host: Pin<&mut PanelHost>) -> AssetResult<()> {
        match self {
            Self::Practice(panel) => panel.leave(host.practice_access().router),
            Self::Players(players) => players.leave(host.entry_host())?,
            Self::Audio(screen) => screen.clear(),
            Self::Folders(picker) => {
                picker.close();
                host.rescan()?;
            }
        }
        Ok(())
    }

    pub fn key(&mut self, host: Pin<&mut PanelHost>, event: &ScreenInput<'_>) -> AssetResult<()> {
        match self {
            Self::Players(players) => players.key(host.entry_host(), event)?,
            Self::Practice(_) => {}
            Self::Audio(screen) => screen.active().key(host.devices_panel(), event)?,
            Self::Folders(_) => paths_key(host.options(), event)?,
        }
        Ok(())
    }

    pub fn navigate(&mut self, host: Pin<&mut PanelHost>, event: &Navigation) -> AssetResult<()> {
        match self {
            Self::Practice(_) => {
                let access = host.practice_access();
                access
                    .desktop
                    .practice(access.router, access.audio.output(), event)?;
            }
            Self::Audio(screen) => screen
                .active()
                .dispatch(host.devices_panel(), event.button)?,
            Self::Players(players) => players.navigate(host.entry_host(), event.button)?,
            Self::Folders(picker) => picker.control(host.options(), event.button)?,
        }
        Ok(())
    }

    pub fn draw(
        &mut self,
        host: Pin<&mut PanelHost>,
        painter: &Painter,
        window: Pin<&mut Window>,
        audio: &Session,
    ) -> AssetResult<()> {
        match self {
            Self::Practice(panel) => panel.draw(audio.inputs(), window, painter),
            Self::Players(players) => players.draw(host.entry_host(), painter, window),
            Self::Audio(screen) => screen.paint(painter, window),
            Self::Folders(picker) => picker.paint(painter, window),
        }
    }
}
