//! Finds the real letters where a PDF gives wrong ones.
//!
//! macOS numbers the letters of a font in the order the document uses them. A
//! drawing with no Unicode value, such as the joined "tt" of "settings", gets
//! its own number as its text, so "settings" reads "se!ings". The drawing is
//! right, so it is compared with letters that are known.

use std::collections::{BTreeMap, HashMap};

use hayro_interpret::kurbo::{stroke, Affine, BezPath, Point, Shape as _, Stroke, StrokeOpts};

use super::page::Page;

/// The number macOS gives to the first letter of a font.
const FIRST_CODE: u32 = 33;
const JOINED: [&str; 14] = [
    "ff", "fi", "fl", "ffi", "ffl", "tt", "ti", "tf", "ft", "fj", "tti", "st", "ct", "Th",
];
/// Likeness, from 0 to 1, to a drawing of the same typeface.
const SAME_DRAWING: f64 = 0.92;
/// Likeness to the same letter in another typeface.
const SAME_LETTER: f64 = 0.85;
/// How far ahead of any other letter a less certain one must be.
const CLEAR_LEAD: f64 = 0.08;
/// Marks a second drawing of the same letter.
const VARIANT: char = '\u{1}';
/// Stands for a letter that could not be recognized.
pub const UNKNOWN: char = '\u{fffd}';

const COLUMNS: usize = 20;
const ROWS: usize = 26;
type Raster = Vec<f64>;

/// The drawings that a document uses, by font and then by code.
#[derive(Default)]
pub struct Fonts(HashMap<u128, Font>);

#[derive(Default)]
struct Font {
    name: String,
    drawings: BTreeMap<u32, Drawing>,
}

#[derive(Clone)]
struct Drawing {
    text: String,
    outline: BezPath,
    advance: f64,
}

impl Fonts {
    pub fn is_known(&self, font: u128, code: u32) -> bool {
        self.0
            .get(&font)
            .is_some_and(|font| font.drawings.contains_key(&code))
    }

    pub fn add(
        &mut self,
        font: u128,
        name: &str,
        code: u32,
        text: &str,
        outline: BezPath,
        advance: f64,
    ) {
        let font = self.0.entry(font).or_default();
        if font.name.is_empty() {
            font.name = name.to_owned();
        }
        let text = text.to_owned();
        let drawing = Drawing {
            text,
            outline,
            advance,
        };
        font.drawings.insert(code, drawing);
    }

    pub fn repair(&self, pages: &mut [Page]) {
        let mut fixes: HashMap<(u128, u32), String> = HashMap::new();
        let mut plain: Option<Letters> = None;
        for (key, font) in &self.0 {
            if !font.is_renumbered() {
                continue;
            }
            let mut own: Option<Letters> = None;
            let suspects = font.drawings.iter().filter(|(code, d)| is_code(d, **code));
            for (code, drawing) in suspects {
                let own = own.get_or_insert_with(|| self.letters_of(&font.name));
                let plain = plain.get_or_insert_with(plain_letters);
                let text = recognize(drawing, own, plain);
                if text != drawing.text {
                    fixes.insert((*key, *code), text);
                }
            }
        }
        for glyph in pages.iter_mut().flat_map(|page| &mut page.glyphs) {
            if let Some(text) = glyph.source.and_then(|source| fixes.get(&source)) {
                glyph.text.clone_from(text);
            }
        }
    }

    /// The letters of a typeface whose text is not in doubt.
    fn letters_of(&self, name: &str) -> Letters {
        let mut letters = Letters::default();
        for font in self.0.values().filter(|font| font.name == name) {
            let is_renumbered = font.is_renumbered();
            for (code, drawing) in &font.drawings {
                if !(is_renumbered && is_code(drawing, *code)) {
                    letters.add(drawing);
                }
            }
        }
        letters.join();
        letters
    }
}

fn is_code(drawing: &Drawing, code: u32) -> bool {
    char::from_u32(code).is_some_and(|c| drawing.text.chars().eq([c]))
}

impl Font {
    /// The codes run from the first one with no holes to speak of.
    fn is_renumbered(&self) -> bool {
        let codes = &self.drawings;
        let (Some(first), Some(last)) = (codes.keys().next(), codes.keys().last()) else {
            return false;
        };
        let count = codes.len() as u32;
        *first <= FIRST_CODE + 1
            && *first >= FIRST_CODE
            && *last < FIRST_CODE + count + count / 6 + 1
    }
}

/// Known letters, with the joined ones made from them.
#[derive(Default)]
struct Letters(HashMap<String, (Drawing, Raster)>);

impl Letters {
    fn add(&mut self, drawing: &Drawing) {
        if !drawing.text.trim().is_empty() && !self.0.contains_key(&drawing.text) {
            let raster = raster(&drawing.outline, drawing.advance);
            let letter = (drawing.clone(), raster);
            self.0.insert(drawing.text.clone(), letter);
        }
    }

    fn join(&mut self) {
        for text in JOINED {
            let mut outline = BezPath::new();
            let mut advance = 0.0;
            let mut buffer = [0; 4];
            let parts = text
                .chars()
                .map(|c| self.0.get(c.encode_utf8(&mut buffer) as &str));
            let Some(parts) = parts.collect::<Option<Vec<_>>>() else {
                continue;
            };
            for (part, _) in parts {
                outline.extend(Affine::translate((advance, 0.0)) * &part.outline);
                advance += part.advance;
            }
            self.add(&Drawing {
                text: text.to_owned(),
                outline,
                advance,
            });
        }
    }

    fn likeness(&self, text: &str, raster: &Raster) -> f64 {
        self.0
            .get(text)
            .map_or(0.0, |(_, own)| likeness(own, raster))
    }

    /// The most similar letter, its likeness, and its lead over the next one.
    fn closest(&self, raster: &Raster, advance: f64) -> Option<(&str, f64, f64)> {
        let mut found: Vec<(&str, f64)> = self
            .0
            .iter()
            .filter(|(_, (drawing, _))| (0.6..1.6).contains(&(drawing.advance / advance.max(1.0))))
            .map(|(text, (_, own))| (text.trim_end_matches(VARIANT), likeness(own, raster)))
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let (text, best) = *found.first()?;
        let next = found.iter().find(|(other, _)| *other != text);
        Some((
            text,
            best,
            best - next.map_or(0.0, |(_, likeness)| *likeness),
        ))
    }
}

/// The text of a drawing. It is empty for the symbol of an icon font, and a
/// replacement mark for a letter that should be there but is not known.
fn recognize(drawing: &Drawing, own: &Letters, plain: &Letters) -> String {
    let raster = raster(&drawing.outline, drawing.advance);
    let given = plain.likeness(&drawing.text, &raster);
    let similar = plain.closest(&raster, drawing.advance);
    let best = similar.map_or(0.0, |(_, likeness, _)| likeness);
    // The number of a letter can be the letter itself, by chance.
    if given >= SAME_LETTER && given >= best - 0.05 {
        return drawing.text.clone();
    }
    let same = own.closest(&raster, drawing.advance);
    // Another typeface is never quite the same, so it needs less to win.
    if let Some((text, likeness, _)) = same {
        if likeness >= SAME_DRAWING && likeness > best + 0.02 {
            return text.to_owned();
        }
    }
    let is_letter = !own.0.is_empty();
    match similar {
        Some((text, likeness, lead))
            if likeness >= SAME_LETTER || is_letter && likeness >= 0.75 && lead >= CLEAR_LEAD =>
        {
            text.to_owned()
        }
        _ if is_letter => UNKNOWN.to_string(),
        _ => String::new(),
    }
}

/// How much of each square of a grid the drawing covers, slightly blurred.
fn raster(outline: &BezPath, advance: f64) -> Raster {
    let (width, height) = (advance.max(1.0) / COLUMNS as f64, 1250.0 / ROWS as f64);
    let bounds = outline.bounding_box();
    let covered = |column: usize, row: usize| {
        let samples = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
        let inside = samples.iter().filter(|(x, y)| {
            let point = Point::new(
                (column as f64 + x) * width,
                (row as f64 + y) * height - 250.0,
            );
            bounds.contains(point) && outline.winding(point) != 0
        });
        inside.count() as f64 / 4.0
    };
    let sharp: Vec<f64> = (0..ROWS * COLUMNS)
        .map(|index| covered(index % COLUMNS, index / COLUMNS))
        .collect();
    let mut blurred = vec![0.0; sharp.len()];
    for (index, value) in blurred.iter_mut().enumerate() {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        for y in row.saturating_sub(1)..=(row + 1).min(ROWS - 1) {
            for x in column.saturating_sub(1)..=(column + 1).min(COLUMNS - 1) {
                let near = x.abs_diff(column) + y.abs_diff(row);
                *value += sharp[y * COLUMNS + x] / f64::from(1 << near);
            }
        }
    }
    blurred
}

fn likeness(a: &Raster, b: &Raster) -> f64 {
    let product = |a: &Raster, b: &Raster| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    product(a, b) / (product(a, a) * product(b, b)).sqrt().max(1e-9)
}

/// Letters of the typeface that is built into the PDF reader.
fn plain_letters() -> Letters {
    let mut letters = Letters::default();
    if let Ok(fonts) = super::page::fonts(&sample_pdf()) {
        for font in fonts.0.values() {
            font.drawings
                .values()
                .for_each(|drawing| letters.add(drawing));
        }
    }
    letters.join();
    letters.add(&flat_three());
    letters
}

/// The other common form of the 3, with a straight top.
fn flat_three() -> Drawing {
    let mut line = BezPath::new();
    line.move_to((70.0, 685.0));
    line.line_to((460.0, 685.0));
    line.line_to((190.0, 415.0));
    line.curve_to((330.0, 440.0), (460.0, 350.0), (460.0, 220.0));
    line.curve_to((460.0, 100.0), (375.0, 22.0), (265.0, 22.0));
    line.curve_to((175.0, 22.0), (105.0, 75.0), (75.0, 155.0));
    Drawing {
        text: format!("3{VARIANT}"),
        outline: stroke(line, &Stroke::new(80.0), &StrokeOpts::default(), 1.0),
        advance: 570.0,
    }
}

fn sample_pdf() -> Vec<u8> {
    let text: String = ('!'..='~').map(|c| format!("{:02x}", c as u32)).collect();
    let content = format!("BT /F 1 Tf <{text}> Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 99 9] /Contents 4 0 R /Resources << /Font << /F << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >> >> >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
    ];
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{object}\nendobj\n", index + 1));
    }
    let table = pdf.len();
    pdf.push_str("xref\n0 5\n0000000000 65535 f \n");
    for offset in offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
    ));
    pdf.into_bytes()
}
