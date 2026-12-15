//! Main menu, configuration pages and highlight sizing.
use super::{
    Intro,
    ffi::{Caption, IntroPainter, ItemKind, OverlayPainter},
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
        let setting = |row: &super::ffi::IntroItem| {
            (row.kind == ItemKind::Setting)
                .then(|| {
                    self.bindings
                        .get(row.binding)
                        .and_then(|(_, value)| value.as_ref())
                        .ok_or("Missing intro setting")
                })
                .transpose()
        };
        let comment = if let Some(value) = setting(current)? {
            &value.long_desc
        } else {
            painter.as_mut().artwork(current.image)?;
            &current.caption.comment
        };
        painter.as_mut().comment(comment)?;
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
            let value = setting(item)?;
            let active = item.enabled && value.is_none_or(|v| v.adjustable());
            painter.as_mut().begin_row(list.alpha)?;
            if row.selected {
                painter
                    .as_mut()
                    .highlight(list.x - list.margin, list.highlight)?;
            }
            let opacity = if active { 1. } else { 0.5 };
            let formatted;
            let title = match value {
                Some(v) if v.short_desc.is_empty() => {
                    formatted = painter.formatted(v)?;
                    formatted.as_slice()
                }
                Some(v) => v.short_desc.as_bytes(),
                None => item.caption.name.as_bytes(),
            };
            let measured = painter.as_mut().option(title, row, list.x, opacity)?;
            width = width.max(measured + 2. * list.margin);
            if let Some(value) = value.filter(|_| row.selected) {
                painter
                    .as_mut()
                    .value(value, list.x + list.margin, list.value_y)?;
            }
            painter.as_mut().end_row();
        }
        self.width = width;
        Ok(())
    }
}

pub(super) fn paint_titles(
    painter: Pin<&mut OverlayPainter>,
    width: f32,
    titles: &[String],
    selected: usize,
) -> Result<f32, cxx::Exception> {
    let labels = titles.iter().map(|title| (title.as_str(), None));
    paint_overlay(painter, width, labels, selected, "", -0.12)
}

pub(super) fn paint_captions(
    painter: Pin<&mut OverlayPainter>,
    width: f32,
    captions: &[Caption],
    selected: usize,
) -> Result<f32, cxx::Exception> {
    let Some(current) = captions.get(selected) else {
        return Ok(width);
    };
    let labels = captions.iter().map(|row| (row.name.as_str(), None));
    paint_overlay(painter, width, labels, selected, &current.comment, -0.12)
}

pub(crate) fn paint_overlay<'a>(
    mut painter: Pin<&mut OverlayPainter>,
    width: f32,
    labels: impl ExactSizeIterator<Item = (&'a str, Option<[f32; 4]>)>,
    selected: usize,
    comment: &str,
    bottom: f32,
) -> Result<f32, cxx::Exception> {
    let mut panel = super::overlay(width, painter.line_height()?, labels.len());
    painter.as_mut().backdrop(width, panel.height)?;
    for (index, (label, color)) in labels.enumerate() {
        let measured =
            painter
                .as_mut()
                .label(label.as_bytes(), index == selected, panel.x, panel.y)?;
        if let Some(color) = color {
            painter.as_mut().icon(color, panel.x, panel.y, 0.04)?;
        }
        panel.measure(measured);
    }
    if !comment.is_empty() {
        painter.hint(comment.as_bytes(), bottom)?;
    }
    Ok(panel.next_width)
}
