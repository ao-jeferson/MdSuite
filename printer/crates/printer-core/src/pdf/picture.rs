//! Pictures of a print job, as PNG files.

use std::collections::HashMap;

use hayro_interpret::kurbo::Rect;
use hayro_interpret::{CacheKey, ImageData, LumaData, RasterImage};

/// Smaller pictures are bullets, separators, and tracking pixels.
const MIN_POINTS: f64 = 16.0;
/// Pixels kept for each point of the page, enough for a sharp screen.
const DENSITY: f64 = 2.5;
const MAX_PICTURES: usize = 500;

pub struct Picture {
    pub png: Vec<u8>,
}

/// The pictures of a job, each kept once however often it is drawn.
#[derive(Default)]
pub struct Pictures {
    list: Vec<Picture>,
    known: HashMap<u128, Option<usize>>,
}

impl Pictures {
    pub fn add(&mut self, image: &RasterImage<'_>, rect: Rect) -> Option<usize> {
        if rect.width() < MIN_POINTS || rect.height() < MIN_POINTS {
            return None;
        }
        let key = image.cache_key();
        if let Some(known) = self.known.get(&key) {
            return *known;
        }
        let mut index = None;
        if self.list.len() < MAX_PICTURES {
            let target = (
                (rect.width() * DENSITY).ceil() as u32,
                (rect.height() * DENSITY).ceil() as u32,
            );
            image.with_rgba(
                |color, alpha| {
                    if let Some(png) = encode(&color, alpha.as_ref(), target, rect.width()) {
                        index = Some(self.list.len());
                        self.list.push(Picture { png });
                    }
                },
                None,
            );
        }
        self.known.insert(key, index);
        index
    }

    pub fn finish(self) -> Vec<Picture> {
        self.list
    }
}

fn encode(
    color: &ImageData,
    alpha: Option<&LumaData>,
    target: (u32, u32),
    width_points: f64,
) -> Option<Vec<u8>> {
    let (source_width, source_height) = (color.width(), color.height());
    if source_width == 0 || source_height == 0 {
        return None;
    }
    let width = source_width.min(target.0.max(1));
    let height = source_height.min(target.1.max(1));
    let color = match color {
        ImageData::Rgb(rgb) => scale(&rgb.data, 3, (source_width, source_height), (width, height)),
        ImageData::Luma(luma) => scale(
            &luma.data,
            1,
            (source_width, source_height),
            (width, height),
        )?
        .into_iter()
        .flat_map(|value| [value; 3])
        .collect::<Vec<_>>()
        .into(),
    }?;
    let alpha = match alpha {
        Some(alpha) => Some(scale(
            &alpha.data,
            1,
            (alpha.width, alpha.height),
            (width, height),
        )?),
        None => None,
    };
    let is_visible = |value: &u8| *value > 8;
    if alpha
        .as_ref()
        .is_some_and(|alpha| !alpha.iter().any(is_visible))
    {
        return None;
    }
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for (index, rgb) in color.as_chunks::<3>().0.iter().enumerate() {
        pixels.extend_from_slice(rgb);
        pixels.push(alpha.as_ref().map_or(255, |alpha| alpha[index]));
    }
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    // Keeps the printed size in programs that honor the resolution.
    let per_meter = (f64::from(width) / width_points * 72.0 / 0.0254).round() as u32;
    encoder.set_pixel_dims(Some(png::PixelDimensions {
        xppu: per_meter,
        yppu: per_meter,
        unit: png::Unit::Meter,
    }));
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(png)
}

/// Average the source pixels that each target pixel covers.
fn scale(data: &[u8], channels: usize, from: (u32, u32), to: (u32, u32)) -> Option<Vec<u8>> {
    let (from_width, from_height) = (from.0 as usize, from.1 as usize);
    let (width, height) = (to.0 as usize, to.1 as usize);
    if data.len() < from_width * from_height * channels || from_width == 0 || from_height == 0 {
        return None;
    }
    if from == to {
        return Some(data[..width * height * channels].to_vec());
    }
    let span = |index: usize, to: usize, from: usize| {
        let start = index * from / to;
        start..((index + 1) * from / to).clamp(start + 1, from)
    };
    let mut out = Vec::with_capacity(width * height * channels);
    for y in 0..height {
        let rows = span(y, height, from_height);
        for x in 0..width {
            let columns = span(x, width, from_width);
            let count = rows.len() * columns.len();
            for channel in 0..channels {
                let sum: usize = rows
                    .clone()
                    .flat_map(|row| columns.clone().map(move |column| (row, column)))
                    .map(|(row, column)| {
                        usize::from(data[(row * from_width + column) * channels + channel])
                    })
                    .sum();
                out.push((sum / count) as u8);
            }
        }
    }
    Some(out)
}
