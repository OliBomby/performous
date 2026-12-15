//! Main menu, configuration pages and highlight sizing.
use super::{
    Intro,
    ffi::{IntroPainter, ItemKind},
    rotation,
};
use std::pin::Pin;

impl Intro {
    pub fn paint(
        &mut self,
        mut painter: Pin<&mut IntroPainter>,
        ticks: u32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        painter
            .as_mut()
            .background(&crate::display::hue_rotation(rotation(ticks)))?;
        let items = self.items();
        let current = items.get(self.selected()).ok_or("Missing intro item")?;
        if current.kind != ItemKind::Setting {
            painter.as_mut().artwork(current.image)?;
        }
        painter.as_mut().comment(current)?;
        if self.level() > 0 {
            painter.as_mut().help()?;
        }

        // The highlight follows the previous frame's widest visible title.
        // Neither the value nor an off-screen title affects that width.
        let list = self.list();
        painter.as_mut().size_highlight(self.width, 0.038)?;
        let mut width = 0_f32;
        for row in &list.rows[..list.count] {
            let item = &items[row.index];
            let setting = item.kind == ItemKind::Setting;
            let active = item.enabled && (!setting || painter.adjustable(item.binding)?);
            painter.as_mut().begin_row(list.alpha)?;
            if row.selected {
                painter
                    .as_mut()
                    .highlight(list.x - list.margin, list.highlight)?;
            }
            let opacity = if active { 1. } else { 0.5 };
            let measured = painter.as_mut().option(item, row, list.x, opacity)?;
            width = width.max(measured + 2. * list.margin);
            if row.selected && setting {
                painter
                    .as_mut()
                    .value(item.binding, list.x + list.margin, list.value_y)?;
            }
            painter.as_mut().end_row();
        }
        self.width = width;
        Ok(())
    }
}
