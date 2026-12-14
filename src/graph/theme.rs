//! Text templates use the first style, x and y attributes independently.
//! They can belong to different text nodes in the same SVG.
use super::{color, ffi::TextTheme};
use crate::number::{integer, number, numeric_prefix};
use roxmltree::{Document, ParsingOptions};

const SVG: &str = "http://www.w3.org/2000/svg";

impl Default for TextTheme {
    fn default() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            x: 0.0,
            y: 0.0,
            font_size: 16.0,
            font_family: String::new(),
            font_weight: String::new(),
            font_style: String::new(),
            anchor: String::new(),
            stroke_width: 0.0,
            miter_limit: 1.0,
            join: String::new(),
            cap: String::new(),
            fill: [1.0; 4],
            stroke: [1.0; 4],
            unknown_colors: Vec::new(),
        }
    }
}

fn css_float(value: &str) -> f32 {
    numeric_prefix(value, true)
        .and_then(|v| v.parse().ok())
        .filter(|v: &f32| v.is_finite())
        .unwrap_or_default()
}

impl TextTheme {
    fn properties(&mut self, style: &str) {
        for token in style.split(';') {
            let Some((name, value)) = token.split_once(':') else {
                continue;
            };
            let word = || value.split_ascii_whitespace().next().unwrap_or_default();
            match name {
                // Fractional font sizes were read with an integer extractor.
                "font-size" => self.font_size = integer(value).unwrap_or_default() as f32,
                "font-family" => self.font_family = value.into(),
                "font-style" => self.font_style = value.into(),
                "font-weight" => self.font_weight = value.into(),
                "text-anchor" => self.anchor = value.into(),
                "stroke-linejoin" => self.join = word().into(),
                "stroke-linecap" => self.cap = word().into(),
                "stroke-width" => self.stroke_width = css_float(value),
                "stroke-miterlimit" => self.miter_limit = css_float(value),
                "fill-opacity" => self.fill[3] = css_float(value),
                "stroke-opacity" => self.stroke[3] = css_float(value),
                "fill" | "stroke" => {
                    let value = word();
                    let parsed = color(value);
                    if !parsed.known {
                        self.unknown_colors.push(value.into());
                    }
                    // Assignment replaces alpha too, so CSS property order matters.
                    if name == "fill" {
                        self.fill = parsed.channels;
                    } else {
                        self.stroke = parsed.channels;
                    }
                }
                _ => {}
            }
        }
    }
}

pub fn text_theme(xml: &str) -> Result<TextTheme, String> {
    let doc = Document::parse_with_options(
        xml,
        ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .map_err(|e| e.to_string())?;
    let root = doc.root_element();
    let missing = |key: &str| format!("Unable to find text theme info {key}");
    if !root.has_tag_name((SVG, "svg")) {
        return Err(missing("width"));
    }
    let extent = |key: &str| number::<f32>(root.attribute(key).ok_or_else(|| missing(key))?);
    let attr = |key: &str| {
        root.descendants()
            .filter(|n| n.has_tag_name((SVG, "text")))
            .find_map(|n| n.attribute(key))
            .ok_or_else(|| missing(key))
    };
    let mut theme = TextTheme {
        width: extent("width")?,
        height: extent("height")?,
        ..Default::default()
    };
    theme.properties(attr("style")?);
    theme.x = number(attr("x")?)?;
    theme.y = number(attr("y")?)?;
    Ok(theme)
}
