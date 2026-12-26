//! Letters joined into stretches of a line.

use std::rc::Rc;

use hayro_interpret::kurbo::{Point, Rect};

use super::page::{Font, Glyph, Link};

/// Letters further apart than this, in font sizes, are not the same sentence.
const SEGMENT_GAP: f64 = 0.95;
const SPACE_GAP: f64 = 0.17;

#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub text: String,
    pub font: Font,
    /// Only a color that says something, not a shade of gray.
    pub color: Option<u32>,
    pub link: Option<Rc<str>>,
}

/// Part of a line with no wide gap inside.
#[derive(Debug, Clone)]
pub struct Segment {
    pub rect: Rect,
    pub baseline: f64,
    pub size: f64,
    pub spans: Vec<Span>,
    /// Where the bullet drawn before the text is.
    pub bullet: Option<f64>,
    pub quoted: bool,
    /// Width of the first word, to tell a full line from one that was broken.
    pub first_word: f64,
    pub char_width: f64,
}

impl Segment {
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }

    pub fn is_mono(&self) -> bool {
        self.spans.iter().all(|span| span.font.mono)
    }

    pub fn is_bold(&self) -> bool {
        self.spans
            .iter()
            .all(|span| span.font.bold || span.text.trim().is_empty())
    }
}

pub fn segments(mut glyphs: Vec<Glyph>, links: &[Link]) -> Vec<Segment> {
    glyphs.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let mut lines: Vec<Vec<Glyph>> = Vec::new();
    for glyph in glyphs {
        // A note number or an icon sits a little off the line it belongs to.
        let line = lines.iter_mut().rev().take(4).find(|line| {
            let first = &line[0];
            let (small, large) = (first.size.min(glyph.size), first.size.max(glyph.size));
            let near = if small < large * 0.85 {
                0.45 * large
            } else {
                0.3 * small
            };
            (first.baseline - glyph.baseline).abs() <= near
        });
        match line {
            Some(line) => line.push(glyph),
            None => lines.push(vec![glyph]),
        }
    }
    let mut segments = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let mut current: Vec<Glyph> = Vec::new();
        for glyph in line {
            if let Some(last) = current.iter().rev().find(|last| !is_blank(last)) {
                let is_far = glyph.x0 - last.x1 > SEGMENT_GAP * last.size.max(glyph.size);
                if is_far && !is_blank(&glyph) {
                    segments.extend(segment(std::mem::take(&mut current), links));
                }
            }
            current.push(glyph);
        }
        segments.extend(segment(current, links));
    }
    segments.sort_by(|a, b| a.baseline.total_cmp(&b.baseline));
    segments
}

fn is_blank(glyph: &Glyph) -> bool {
    glyph.text.trim().is_empty()
}

fn segment(glyphs: Vec<Glyph>, links: &[Link]) -> Option<Segment> {
    let start = glyphs.iter().position(|glyph| !is_blank(glyph))?;
    let end = glyphs.iter().rposition(|glyph| !is_blank(glyph))?;
    let glyphs = &glyphs[start..=end];
    // The line belongs to the size that most of its letters have.
    let size = glyphs
        .iter()
        .map(|glyph| glyph.size)
        .max_by(|a, b| {
            let count = |size: f64| {
                glyphs
                    .iter()
                    .filter(|g| (g.size - size).abs() < 0.1)
                    .count()
            };
            count(*a).cmp(&count(*b))
        })
        .unwrap_or(1.0);
    let baseline = glyphs
        .iter()
        .find(|glyph| (glyph.size - size).abs() < 0.1)?
        .baseline;
    let is_mono = glyphs
        .iter()
        .all(|glyph| glyph.font.mono || is_blank(glyph));
    let char_width = glyphs[0].x1 - glyphs[0].x0;
    let mut spans: Vec<Span> = Vec::new();
    let mut first_word = None;
    let mut last: Option<&Glyph> = None;
    for glyph in glyphs {
        let mut spaces = 0;
        if let Some(last) = last {
            let gap = glyph.x0 - last.x1;
            if is_mono && char_width > 0.0 {
                spaces = (gap / char_width).round().max(0.0) as usize;
            } else if gap > SPACE_GAP * glyph.size {
                spaces = 1;
            }
            // Bold imitated by drawing the letter twice.
            if last.text == glyph.text && (glyph.x0 - last.x0).abs() < 0.1 * glyph.size {
                continue;
            }
        }
        let is_space = glyph.text == " " || glyph.text == "\u{a0}";
        if is_space && !is_mono {
            spaces = 1;
        }
        if (spaces > 0 || is_space) && first_word.is_none() {
            first_word = Some(last.map_or(0.0, |last| last.x1 - glyphs[0].x0));
        }
        let middle = Point::new(
            (glyph.x0 + glyph.x1) / 2.0,
            glyph.baseline - glyph.size * 0.3,
        );
        let link = links.iter().find(|link| link.rect.contains(middle));
        let mut text = " ".repeat(spaces);
        if !is_space {
            text.push_str(&glyph.text);
        } else if is_mono {
            text.push(' ');
        }
        let ends_blank = spans.last().is_some_and(|span| span.text.ends_with(' '));
        if ends_blank && !is_mono {
            text = text.trim_start().to_owned();
        }
        last = Some(glyph);
        let span = Span {
            text,
            font: glyph.font,
            color: Some(glyph.color).filter(|color| is_vivid(*color)),
            link: link.map(|link| link.url.clone()),
        };
        match spans.last_mut() {
            // A space takes the style of what comes before it.
            Some(last) if span.text.trim().is_empty() => last.text.push_str(&span.text),
            Some(last)
                if (last.font, last.color, &last.link) == (span.font, span.color, &span.link) =>
            {
                last.text.push_str(&span.text)
            }
            _ if span.text.is_empty() => {}
            _ => spans.push(span),
        }
    }
    let (x0, x1) = (glyphs[0].x0, glyphs[glyphs.len() - 1].x1);
    Some(Segment {
        rect: Rect::new(x0, baseline - size * 0.8, x1, baseline + size * 0.2),
        baseline,
        size,
        spans,
        bullet: None,
        quoted: false,
        first_word: first_word.unwrap_or(x1 - x0),
        char_width,
    })
}

fn is_vivid(color: u32) -> bool {
    let [_, r, g, b] = color.to_be_bytes();
    r.max(g).max(b) - r.min(g).min(b) >= 70
}
