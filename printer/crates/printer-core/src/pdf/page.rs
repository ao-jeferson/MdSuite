//! What a printed page holds: positioned letters, shapes, pictures, and links.
//! Coordinates are in points, with the origin at the top left.

use std::collections::HashMap;
use std::rc::Rc;

use hayro_interpret::font::{Glyph as PdfGlyph, GlyphRun, OutlineGlyph, Type3Glyph};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::object::{self, Array, Dict};
use hayro_interpret::hayro_syntax::page::Page as PdfPage;
use hayro_interpret::hayro_syntax::Pdf;
use hayro_interpret::kurbo::{Affine, BezPath, Point, Rect, Shape as _};
use hayro_interpret::{
    interpret_page, BlendMode, CacheKey, ClipPath, Context, Device, DrawMode, DrawProps, Image,
    ImageDrawProps, InterpreterCache, InterpreterSettings, Paint, RectExt, SoftMask, TransformExt,
};

use super::picture::{Picture, Pictures};
use super::repair::Fonts;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Font {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
}

#[derive(Debug, Clone)]
pub struct Glyph {
    /// Empty for a picture in an icon font, which has no text.
    pub text: String,
    pub x0: f64,
    pub x1: f64,
    pub baseline: f64,
    pub size: f64,
    pub font: Font,
    /// Share of the letter's square that is painted, where the font does not
    /// say how bold it is.
    ink: Option<f64>,
    /// The font and the code that drew the letter.
    pub source: Option<(u128, u32)>,
    /// `0xRRGGBB`.
    pub color: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct Shape {
    pub rect: Rect,
    pub filled: bool,
}

#[derive(Debug, Clone)]
pub struct PlacedPicture {
    pub rect: Rect,
    pub picture: usize,
}

#[derive(Debug, Clone)]
pub struct Link {
    pub rect: Rect,
    pub url: Rc<str>,
}

#[derive(Debug, Default)]
pub struct Page {
    pub width: f64,
    pub height: f64,
    pub glyphs: Vec<Glyph>,
    pub shapes: Vec<Shape>,
    pub pictures: Vec<PlacedPicture>,
    pub links: Vec<Link>,
}

pub fn read(data: &[u8]) -> Result<(Vec<Page>, Vec<Picture>), String> {
    let mut memory = Memory::default();
    let mut pages = read_pages(data, &mut memory)?;
    memory.fonts.repair(&mut pages);
    find_bold(&mut pages);
    Ok((pages, memory.pictures.finish()))
}

/// Only the letters that a file draws, by font.
pub fn fonts(data: &[u8]) -> Result<Fonts, String> {
    let mut memory = Memory::default();
    read_pages(data, &mut memory)?;
    Ok(memory.fonts)
}

/// What is kept from one page to the next.
#[derive(Default)]
struct Memory {
    styles: HashMap<u128, (Font, String)>,
    ink: HashMap<u128, f64>,
    fonts: Fonts,
    pictures: Pictures,
}

fn read_pages(data: &[u8], memory: &mut Memory) -> Result<Vec<Page>, String> {
    let pdf = Pdf::new(data.to_vec()).map_err(|error| format!("{error:?}"))?;
    let cache = InterpreterCache::new();
    let mut pages = Vec::new();
    for page in pdf.pages().iter() {
        let (width, height) = page.render_dimensions();
        let (width, height) = (f64::from(width), f64::from(height));
        let area = Rect::new(0.0, 0.0, width, height);
        let transform = page.initial_transform(true).to_kurbo();
        let settings = InterpreterSettings::default();
        let mut context = Context::new(transform, area, &cache, pdf.xref(), settings);
        let mut reader = Reader {
            page: Page {
                width,
                height,
                links: links(page, transform),
                ..Page::default()
            },
            clips: vec![area],
            memory,
        };
        interpret_page(page, &mut context, &mut reader);
        pages.push(reader.page);
    }
    Ok(pages)
}

fn links(page: &PdfPage<'_>, transform: Affine) -> Vec<Link> {
    let Some(annotations) = page.raw().get::<Array<'_>>("Annots") else {
        return Vec::new();
    };
    annotations
        .filter_iter::<Dict<'_>>()
        .filter_map(|annotation| {
            let rect = annotation.get::<object::Rect>("Rect")?.to_kurbo();
            let uri = annotation
                .get::<Dict<'_>>("A")?
                .get::<object::String<'_>>("URI")?;
            let url = String::from_utf8_lossy(uri.as_bytes()).into_owned();
            Some(Link {
                rect: transform.transform_rect_bbox(rect),
                url: url.into(),
            })
        })
        .collect()
}

struct Reader<'r> {
    page: Page,
    /// Visible area at each level of clipping.
    clips: Vec<Rect>,
    memory: &'r mut Memory,
}

impl Reader<'_> {
    fn clip(&self) -> Rect {
        self.clips.last().copied().unwrap_or(Rect::ZERO)
    }

    fn font(&mut self, glyph: &OutlineGlyph, key: u128) -> &(Font, String) {
        self.memory.styles.entry(key).or_insert_with(|| {
            let Some(data) = glyph.font_data() else {
                return Default::default();
            };
            let name = data.postscript_name.unwrap_or_default();
            let lower = name.to_lowercase();
            let named = |names: &[&str]| names.iter().any(|part| lower.contains(part));
            let font = Font {
                bold: data.weight.is_some_and(|weight| weight >= 600)
                    || named(&["bold", "black", "heavy"])
                    || lower.ends_with("-medi"),
                italic: data.is_italic || named(&["italic", "oblique"]),
                mono: data.is_monospace
                    || named(&["mono", "menlo", "consol", "courier", "monaco", "typewriter"]),
            };
            (font, name)
        })
    }

    /// Remember what the glyph looks like, and say where it is from.
    fn source(&mut self, glyph: &OutlineGlyph, text: &str) -> (u128, u32) {
        let (key, code) = (glyph.identifier().font_key(), glyph.char_code());
        if !self.memory.fonts.is_known(key, code) {
            let name = self.font(glyph, key).1.clone();
            let advance = f64::from(glyph.advance_width().unwrap_or(500.0));
            let outline = glyph.outline();
            self.memory
                .fonts
                .add(key, &name, code, text, outline, advance);
        }
        (key, code)
    }

    fn ink_of<'a>(&mut self, glyph: &Type3Glyph<'a>, paint: &Paint<'a>) -> f64 {
        *self.memory.ink.entry(glyph.cache_key()).or_insert_with(|| {
            let mut meter = InkMeter(0.0);
            glyph.interpret(&mut meter, Affine::IDENTITY, Affine::IDENTITY, paint);
            meter.0
        })
    }

    fn shape(&mut self, rect: Rect, props: &DrawProps<'_>, filled: bool) {
        let rect = props
            .transform
            .transform_rect_bbox(rect)
            .intersect(self.clip());
        let is_visible = !matches!(&props.paint, Paint::Color(_)) || solid(&props.paint).is_some();
        if is_visible && (rect.width() > 0.0 || rect.height() > 0.0) {
            self.page.shapes.push(Shape { rect, filled });
        }
    }
}

impl<'a> Device<'a> for Reader<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.shape(
            path.bounding_box(),
            &props,
            matches!(mode, DrawMode::Fill(_)),
        );
    }

    fn push_clip_path(&mut self, path: &ClipPath) {
        let clip = self.clip().intersect(path.path.bounding_box());
        self.clips.push(clip);
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
    }

    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }

    fn pop_transparency_group(&mut self) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        let color = solid(&props.paint).unwrap_or(0);
        let clip = self.clip();
        for glyph in run.glyphs() {
            let text: String = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(text)) => text,
                None => String::new(),
            };
            let text: String = text.chars().filter(|c| is_text(*c)).map(letters).collect();
            // Letters out of sight count too, to tell how the font is numbered.
            let source = match &**glyph {
                PdfGlyph::Outline(glyph) => Some(self.source(glyph, &text)),
                PdfGlyph::Type3(_) => None,
            };
            let transform = props.transform * glyph.transform();
            let start = transform * Point::ZERO;
            // Glyph space has a thousand units to the font size.
            let up = transform * Point::new(0.0, 1000.0) - start;
            let size = -up.y;
            let advance = match &**glyph {
                PdfGlyph::Outline(glyph) => glyph.advance_width(),
                PdfGlyph::Type3(glyph) => glyph.advance_width(),
            };
            let end = transform * Point::new(f64::from(advance.unwrap_or(500.0)), 0.0);
            let middle = Point::new((start.x + end.x) / 2.0, start.y - size * 0.3);
            // Turned text is a watermark or the label of a chart.
            let is_turned = (end.y - start.y).abs() > (end.x - start.x).abs() * 0.1;
            if size < 0.5 || is_turned || !clip.contains(middle) {
                continue;
            }
            let mut font = Font::default();
            let mut ink = None;
            match &**glyph {
                PdfGlyph::Outline(glyph) => {
                    font = self.font(glyph, glyph.identifier().font_key()).0
                }
                PdfGlyph::Type3(glyph) => ink = Some(self.ink_of(glyph, &props.paint)),
            }
            // A font with no italic is printed slanted.
            font.italic |= up.x > size * 0.1;
            self.page.glyphs.push(Glyph {
                text,
                x0: start.x.min(end.x),
                x1: start.x.max(end.x),
                baseline: start.y,
                size,
                font,
                ink,
                source,
                color,
            });
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        let pixels = Rect::new(
            0.0,
            0.0,
            f64::from(image.width()),
            f64::from(image.height()),
        );
        let rect = props
            .transform
            .transform_rect_bbox(pixels)
            .intersect(self.clip());
        let Image::Raster(image) = image else {
            return;
        };
        if let Some(picture) = self.memory.pictures.add(&image, rect) {
            self.page.pictures.push(PlacedPicture { rect, picture });
        }
    }
}

/// Measures the painted area of a letter that is drawn as a picture.
struct InkMeter(f64);

impl<'a> Device<'a> for InkMeter {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, _: &DrawMode) {
        self.0 += (path.area() * props.transform.determinant()).abs();
    }
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, _: &GlyphRun<'_, 'a>, _: DrawProps<'a>, _: &DrawMode) {}
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

/// Browsers print some web fonts as drawings, with no weight. Such text is bold
/// when its letters hold clearly more ink than the same letters usually do.
fn find_bold(pages: &mut [Page]) {
    let mut samples = HashMap::<String, Vec<f64>>::new();
    for glyph in pages.iter().flat_map(|page| &page.glyphs) {
        if let Some(ink) = glyph.ink.filter(|ink| *ink > 0.0) {
            samples.entry(glyph.text.clone()).or_default().push(ink);
        }
    }
    let usual: HashMap<String, f64> = samples
        .into_iter()
        .map(|(text, mut inks)| {
            inks.sort_by(f64::total_cmp);
            (text, inks[inks.len() / 4])
        })
        .collect();
    for page in pages {
        let same_word = |a: &Glyph, b: &Glyph| {
            a.baseline == b.baseline
                && a.size == b.size
                && !a.text.trim().is_empty()
                && !b.text.trim().is_empty()
                && (b.x0 - a.x1).abs() < a.size * 0.17
        };
        for run in page.glyphs.chunk_by_mut(same_word) {
            let (mut ink, mut expected) = (0.0, 0.0);
            for glyph in run.iter() {
                if let (Some(own), Some(usual)) = (glyph.ink, usual.get(&glyph.text)) {
                    ink += own;
                    expected += usual;
                }
            }
            if expected > 0.0 && ink > expected * 1.2 {
                run.iter_mut().for_each(|glyph| glyph.font.bold = true);
            }
        }
    }
}

fn solid(paint: &Paint<'_>) -> Option<u32> {
    let Paint::Color(color) = paint else {
        return None;
    };
    let [r, g, b, a] = color.to_rgba().to_rgba8();
    (a > 0).then(|| u32::from_be_bytes([0, r, g, b]))
}

/// Icon fonts use code points that have no meaning outside of the font.
fn is_text(c: char) -> bool {
    !matches!(c, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{10FFFF}' | '\u{FFFD}')
        && (c == ' ' || !c.is_control())
}

/// Joined letters as the letters they stand for.
fn letters(c: char) -> String {
    match c {
        '\u{FB00}' => "ff".into(),
        '\u{FB01}' => "fi".into(),
        '\u{FB02}' => "fl".into(),
        '\u{FB03}' => "ffi".into(),
        '\u{FB04}' => "ffl".into(),
        '\u{FB05}' | '\u{FB06}' => "st".into(),
        c => c.into(),
    }
}
