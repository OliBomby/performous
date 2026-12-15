//! Text measurements use Pango's pixel extents before the texture is scaled
//! back down to screen units. Tab positions are integer pixel coordinates.
use super::ffi::{Cell, Font, TabStops};

pub fn font(
    anchor: &str,
    weight: &str,
    style: &str,
    size: f32,
    stroke: f32,
    factor: f32,
) -> Result<Font, String> {
    let alignment = match anchor {
        "start" => 0,
        "center" | "middle" => 1,
        "end" => 2,
        _ => return Err(format!("Unknown font alignment '{anchor}'")),
    };
    let weight = match weight {
        "normal" => 400,
        "bold" => 700,
        "bolder" => 800,
        _ => return Err(format!("Unknown font weight '{weight}'")),
    };
    let style = match style {
        "normal" => 0,
        "oblique" => 1,
        "italic" => 2,
        _ => return Err(format!("Unknown font style '{style}'")),
    };
    let scale = factor * 2.0;
    let absolute_size = size * 1024.0 * scale;
    let border = stroke * scale;
    if !scale.is_finite() || scale <= 0.0 || !absolute_size.is_finite() || !border.is_finite() {
        return Err("Invalid text scale".into());
    }
    Ok(Font {
        alignment,
        weight,
        style,
        scale,
        absolute_size,
        border,
        join: 0,
        cap: 0,
    })
}

// Empty fields have never advanced the column number. A line with no
// tabs still counts against the 32-line measurement limit.
fn fields(text: &[u8], sep: u8) -> impl Iterator<Item = (usize, &[u8])> {
    let mut offset = 0;
    text.split(move |&b| b == sep)
        .map(move |part| {
            let start = offset;
            offset += part.len() + 1;
            (start, part)
        })
        .filter(|(_, part)| !part.is_empty())
        .take(32)
}

pub fn cells(text: &[u8]) -> Vec<Cell> {
    let mut cells = Vec::new();
    for (offset, line) in fields(text, b'\n') {
        if !line.contains(&b'\t') {
            continue;
        }
        for (column, (start, part)) in fields(line, b'\t').enumerate() {
            cells.push(Cell {
                start: offset + start,
                len: part.len(),
                column,
                width: 0.0,
            });
        }
    }
    cells
}

pub fn tab_stops(cells: &[Cell], scale: f32, spacer: f32) -> TabStops {
    let mut widths = [0.0_f32; 32];
    let mut tabs = TabStops::default();
    for cell in cells {
        if let Some(width) = widths.get_mut(cell.column) {
            *width = width.max(scale * cell.width);
            tabs.count = tabs.count.max(cell.column + 1);
        }
    }
    let mut position = 0.0;
    for (slot, width) in tabs.positions.iter_mut().zip(widths).take(tabs.count) {
        position += width + spacer;
        *slot = (position + 0.5) as i32;
    }
    tabs
}
