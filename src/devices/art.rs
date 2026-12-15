//! Device icons live for the lifetime of the screen. The background and
//! text are rebuilt on every visit, before enumerating available devices.
use super::{
    Assignment,
    ffi::{Painter, Window},
};
use crate::graph::{
    self,
    ffi::{AudioDevicesTheme, Texture},
};
use cxx::SharedPtr;
use std::pin::Pin;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct PanelArt {
    output: SharedPtr<Texture>,
    mic: SharedPtr<Texture>,
    selector: SharedPtr<Texture>,
    theme: Option<AudioDevicesTheme>,
}

pub fn panel_art(painter: &Painter) -> Result<Box<PanelArt>> {
    Ok(Box::new(PanelArt {
        selector: painter.image("device_selector.svg")?,
        mic: painter.image("sing_pbox.svg")?,
        output: painter.image("icon_pdev.svg")?,
        theme: None,
    }))
}

impl PanelArt {
    pub fn load_theme(&mut self, painter: &Painter) -> Result<()> {
        self.theme = Some(graph::audio_devices_theme(painter)?);
        Ok(())
    }

    pub fn clear(&mut self) {
        self.theme = None;
    }

    pub fn size_icons(&self, painter: &Painter, assignment: &Assignment) -> Result<()> {
        let grid = &assignment.grid;
        if !grid.rows.is_empty() {
            let mut mic = painter.area(&self.mic);
            let mut output = painter.area(&self.output);
            grid.size_icons(&mut mic, &mut output);
            painter.set_area(&self.mic, &mic)?;
            painter.set_area(&self.output, &output)?;
        }
        Ok(())
    }

    pub fn paint(
        &mut self,
        painter: &Painter,
        mut window: Pin<&mut Window>,
        assignment: &Assignment,
    ) -> Result<()> {
        let theme = self.theme.as_mut().ok_or("Missing device theme")?;
        let height = painter.screen_height();
        painter.image_at(window.as_mut(), &theme.bg, &painter.area(&theme.bg))?;
        let grid = &assignment.grid;
        let mut mic = painter.area(&self.mic);
        let mut output = painter.area(&self.output);
        let mut background = painter.area(&theme.device_bg);
        let mut selector = painter.area(&self.selector);
        if !grid.size_rows(&mic, &mut background, &mut selector) {
            return Ok(());
        }
        for row in &grid.rows {
            background.center(row.y);
            painter.place_image(window.as_mut(), &theme.device_bg, &background)?;
            painter.alpha(window.as_mut(), row.alpha, |window| {
                theme.device.dimensions.centered(grid.text_x, row.y);
                theme
                    .device
                    .draw_bytes(painter, window, row.label.as_bytes())
            })?;
        }
        for channel in &grid.channels {
            let (icon, area) = if channel.output {
                (&self.output, &mut output)
            } else {
                (&self.mic, &mut mic)
            };
            let tint = crate::playback::mic_color(&channel.name);
            channel.place(area, &mut selector, height);
            painter.tinted(window.as_mut(), tint, |window| {
                painter.place_image(window, icon, area)
            })?;
        }
        painter.place_image(window.as_mut(), &self.selector, &selector)?;
        let mut bar = painter.area(&theme.comment_bg);
        bar.stretch(1., 0.025);
        for (y, text_y, key) in [
            (
                -0.054,
                -0.067,
                "Use arrow keys to configure. Hit Enter/Start to save and test or Esc/Select to cancel. Ctrl + R to reset defaults",
            ),
            (
                -0.01,
                -0.023,
                "For advanced device configuration, use command line parameter --audio (use --audiohelp for details).",
            ),
        ] {
            bar.middle(0.).screen_bottom(y);
            painter.image_at(window.as_mut(), &theme.comment_bg, &bar)?;
            theme
                .comment
                .dimensions
                .left_at(-0.48)
                .screen_bottom(text_y);
            theme.comment.draw_bytes(
                painter,
                window.as_mut(),
                painter.translate(key)?.as_bytes(),
            )?;
        }
        Ok(())
    }
}
