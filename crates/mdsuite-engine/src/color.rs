//! Color and highlight inside a paragraph.

use crate::document::{Color, Inline};

#[derive(Debug, PartialEq)]
pub enum InlineTag {
    /// The tag changed the style and is not shown.
    Applied,
    /// The tag is not one of ours, so its source is shown.
    Unknown,
}

/// The open `<mark>`, `<span>`, and `<font>` tags. No other HTML has a meaning.
#[derive(Default)]
pub struct InlineTags(Vec<OpenTag>);

struct OpenTag {
    name: &'static str,
    color: Option<Color>,
}

impl InlineTags {
    pub fn push(&mut self, html: &str) -> InlineTag {
        let tag = html.trim_start_matches('<').trim_end_matches('>');
        let (tag, closes) = match tag.strip_prefix('/') {
            Some(tag) => (tag, true),
            None => (tag, false),
        };
        let (name, attributes) = match tag.split_once(char::is_whitespace) {
            Some((name, attributes)) => (name, attributes),
            None => (tag, ""),
        };
        let names = ["mark", "span", "font"];
        let Some(name) = names.into_iter().find(|n| n.eq_ignore_ascii_case(name)) else {
            return InlineTag::Unknown;
        };
        let tag = if closes {
            match self.0.iter().rposition(|open| open.name == name) {
                Some(index) => self.0.remove(index),
                None => return InlineTag::Unknown,
            }
        } else {
            let color = match name {
                "font" => attribute(attributes, "color").and_then(parse_color),
                "span" => attribute(attributes, "style").and_then(style_color),
                _ => None,
            };
            self.0.push(OpenTag { name, color });
            OpenTag { name, color }
        };
        if tag.name == "mark" || tag.color.is_some() {
            InlineTag::Applied
        } else {
            InlineTag::Unknown
        }
    }

    pub fn highlight(&self) -> bool {
        self.0.iter().any(|open| open.name == "mark")
    }

    pub fn color(&self) -> Option<Color> {
        self.0.iter().rev().find_map(|open| open.color)
    }
}

fn attribute<'a>(attributes: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = attributes;
    loop {
        let (key, value) = rest.split_once('=')?;
        let value = value.trim_start();
        let (value, after) = match value.chars().next()? {
            quote @ ('"' | '\'') => value[1..].split_once(quote)?,
            _ => value.split_once(char::is_whitespace).unwrap_or((value, "")),
        };
        if key.trim().eq_ignore_ascii_case(name) {
            return Some(value);
        }
        rest = after;
    }
}

fn style_color(style: &str) -> Option<Color> {
    style.split(';').find_map(|declaration| {
        let (property, value) = declaration.split_once(':')?;
        property
            .trim()
            .eq_ignore_ascii_case("color")
            .then(|| parse_color(value))?
    })
}

fn parse_color(value: &str) -> Option<Color> {
    let value = value.trim().to_ascii_lowercase();
    if let Some(hex) = value.strip_prefix('#') {
        let long: String = match hex.len() {
            3 => hex.chars().flat_map(|c| [c, c]).collect(),
            _ => hex.to_owned(),
        };
        let is_hex = long.len() == 6 && long.bytes().all(|b| b.is_ascii_hexdigit());
        return is_hex.then(|| u32::from_str_radix(&long, 16).ok().map(readable))?;
    }
    if let Some(parts) = value.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
        let mut parts = parts.split([',', ' ']).filter(|part| !part.is_empty());
        let mut next = || parts.next()?.parse::<u8>().ok().map(u32::from);
        return Some(readable(next()? << 16 | next()? << 8 | next()?));
    }
    let rgb = match value.as_str() {
        "black" => 0x000000,
        "blue" => 0x0000ff,
        "brown" => 0xa52a2a,
        "crimson" => 0xdc143c,
        "cyan" | "aqua" => 0x00ffff,
        "darkblue" | "navy" => 0x000080,
        "darkgreen" => 0x006400,
        "darkorange" => 0xff8c00,
        "darkred" => 0x8b0000,
        "deepskyblue" => 0x00bfff,
        "dodgerblue" => 0x1e90ff,
        "gold" => 0xffd700,
        "gray" | "grey" => 0x808080,
        "green" => 0x008000,
        "indigo" => 0x4b0082,
        "lightblue" => 0xadd8e6,
        "lightgray" | "lightgrey" => 0xd3d3d3,
        "lightgreen" => 0x90ee90,
        "lime" => 0x00ff00,
        "magenta" | "fuchsia" => 0xff00ff,
        "maroon" => 0x800000,
        "olive" => 0x808000,
        "orange" => 0xffa500,
        "orangered" => 0xff4500,
        "pink" => 0xffc0cb,
        "purple" => 0x800080,
        "red" => 0xff0000,
        "royalblue" => 0x4169e1,
        "salmon" => 0xfa8072,
        "silver" => 0xc0c0c0,
        "steelblue" => 0x4682b4,
        "teal" => 0x008080,
        "tomato" => 0xff6347,
        "turquoise" => 0x40e0d0,
        "violet" => 0xee82ee,
        "white" => 0xffffff,
        "yellow" => 0xffff00,
        _ => return None,
    };
    Some(readable(rgb))
}

/// Move the color toward black or white until it stands out from the page.
fn readable(rgb: u32) -> Color {
    let adjust = |page: u32, toward: u32| {
        (0..=10)
            .map(|step| mix(rgb, toward, step))
            .find(|color| contrast(*color, page) >= 3.0)
            .unwrap_or(toward)
    };
    Color {
        light: adjust(0xffffff, 0x000000),
        dark: adjust(0x1e1e1e, 0xffffff),
    }
}

fn mix(from: u32, to: u32, tenths: u32) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let part = |color: u32| (color >> shift) & 0xff;
        out | ((part(from) * (10 - tenths) + part(to) * tenths) / 10) << shift
    })
}

/// The WCAG contrast ratio.
fn contrast(a: u32, b: u32) -> f64 {
    let luminance = |color: u32| {
        let part = |shift: u32| {
            let value = f64::from((color >> shift) & 0xff) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(16) + 0.7152 * part(8) + 0.0722 * part(0)
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Turn `==text==` into highlighted runs. Marks next to a space are kept, so
/// `a == b` stays as written.
pub fn split_highlights(content: Vec<Inline>) -> Vec<Inline> {
    let mut out = Vec::with_capacity(content.len());
    for inline in content {
        let Inline::Text { text, style, link } = &inline else {
            out.push(inline);
            continue;
        };
        if style.code || !text.contains("==") {
            out.push(inline);
            continue;
        }
        let mut push = |text: &str, highlight: bool| {
            if !text.is_empty() {
                let mut style = *style;
                style.highlight |= highlight;
                out.push(Inline::Text {
                    text: text.to_owned(),
                    style,
                    link: link.clone(),
                });
            }
        };
        let mut rest = text.as_str();
        while let Some((before, marked, after)) = next_highlight(rest) {
            push(before, false);
            push(marked, true);
            rest = after;
        }
        push(rest, false);
    }
    out
}

fn next_highlight(text: &str) -> Option<(&str, &str, &str)> {
    let is_edge = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace() && c != '=');
    let mut open = None;
    for (index, _) in text.match_indices("==") {
        match open {
            Some(start) if index > start && is_edge(text[start..index].chars().next_back()) => {
                return Some((&text[..start - 2], &text[start..index], &text[index + 2..]));
            }
            None if is_edge(text[index + 2..].chars().next()) => open = Some(index + 2),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_colors_stay_readable_on_both_pages() {
        for name in ["white", "yellow", "navy", "black", "#777", "rgb(1, 2, 3)"] {
            let color = parse_color(name).unwrap();
            assert!(contrast(color.light, 0xffffff) >= 3.0, "{name}");
            assert!(contrast(color.dark, 0x1e1e1e) >= 3.0, "{name}");
        }
        assert_eq!(parse_color("Red").unwrap().light, 0xff0000);
        for name in [
            "",
            "#12",
            "#gggggg",
            "#é1",
            "rgb(1,2)",
            "rgb(300,0,0)",
            "var(--x)",
        ] {
            assert_eq!(parse_color(name), None, "{name}");
        }
    }
}
