use std::path::Path;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, text::LayoutJob, vec2, Color32, FontId, Image, Label, Layout, RichText, Stroke,
    TextFormat, TextStyle, Ui,
};
use mdsuite_desktop::links;
use mdsuite_desktop::strings::Strings;
use mdsuite_desktop::theme::Theme;
use mdsuite_engine::{Alert, Align, Block, Document, Heading, Inline, Style, Token};

const MAX_TEXT_WIDTH: f32 = 760.0;
const MAX_COLUMN_WIDTH: f32 = 360.0;
const BLOCK_GAP: f32 = 12.0;
const LIST_INDENT: f32 = 26.0;
/// Assumed height of a block that has not been laid out yet.
const ESTIMATED_HEIGHT: f32 = 40.0;
/// Time per frame for laying out blocks below the visible part.
const LAYOUT_BUDGET: Duration = Duration::from_millis(6);
/// Nested containers stop indenting once the text column gets this narrow.
const MIN_TEXT_WIDTH: f32 = 120.0;

/// Draws a document and remembers the height of each top-level block, so only
/// the visible part of a long file is laid out on every frame. Blocks further
/// down are measured a few at a time, so a large file opens at once.
pub struct DocumentView {
    heights: Vec<Option<f32>>,
    layout_key: (u32, u32),
    /// Top-level block to bring into view on the next frame.
    scroll_to: Option<usize>,
}

impl DocumentView {
    pub fn new(document: &Document) -> Self {
        Self {
            heights: vec![None; document.blocks.len()],
            layout_key: (0, 0),
            scroll_to: None,
        }
    }

    /// Scroll to a heading. Returns false if the document has no such heading.
    pub fn scroll_to_heading(&mut self, document: &Document, id: &str) -> bool {
        let found = document.blocks.iter().position(|block| {
            let single = Document {
                blocks: vec![block.clone()],
            };
            let has_id = single.outline().iter().any(|heading| heading.id == id);
            has_id
        });
        if found.is_some() {
            self.scroll_to = found;
        }
        found.is_some()
    }

    /// Returns the link that was clicked, if any.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        document: &Document,
        base: &Path,
        strings: &Strings,
    ) -> Option<String> {
        let width = ui.available_width().min(MAX_TEXT_WIDTH);
        let margin = (ui.available_width() - width) / 2.0;
        let layout_key = (width.to_bits(), ui.ctx().pixels_per_point().to_bits());
        if self.layout_key != layout_key {
            self.layout_key = layout_key;
            self.heights.fill(None);
        }

        let deadline = Instant::now() + LAYOUT_BUDGET;
        let mut painter = Painter {
            base,
            strings,
            clicked: None,
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_width(width);
                for (index, block) in document.blocks.iter().enumerate() {
                    let top = ui.cursor().top();
                    if self.scroll_to == Some(index) {
                        self.scroll_to = None;
                        let target = egui::Rect::from_min_size(ui.cursor().min, vec2(1.0, 1.0));
                        ui.scroll_to_rect(target, Some(egui::Align::Min));
                    }
                    let visible = ui.clip_rect().y_range();
                    if let Some(height) = self.heights[index] {
                        if top + height < visible.min || top > visible.max {
                            ui.add_space(height);
                            continue;
                        }
                    } else if top > visible.max
                        && self.scroll_to.is_none()
                        && Instant::now() > deadline
                    {
                        ui.add_space(ESTIMATED_HEIGHT);
                        ui.ctx().request_repaint();
                        continue;
                    }
                    ui.push_id(index, |ui| painter.block(ui, block));
                    ui.add_space(BLOCK_GAP);
                    self.heights[index] = Some(ui.cursor().top() - top);
                }
            });
        });
        painter.clicked
    }
}

struct Painter<'a> {
    base: &'a Path,
    strings: &'a Strings,
    clicked: Option<String>,
}

impl Painter<'_> {
    fn blocks(&mut self, ui: &mut Ui, blocks: &[Block]) {
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                ui.add_space(BLOCK_GAP / 2.0);
            }
            ui.push_id(index, |ui| self.block(ui, block));
        }
    }

    fn block(&mut self, ui: &mut Ui, block: &Block) {
        match block {
            Block::Heading(heading) => self.heading(ui, heading),
            Block::Paragraph(content) => {
                let size = TextStyle::Body.resolve(ui.style()).size;
                self.inlines(ui, content, size, None);
            }
            Block::Code { tokens, .. } | Block::Html(tokens) => code_block(ui, tokens),
            Block::Rule => {
                ui.add(egui::Separator::default().spacing(BLOCK_GAP));
            }
            Block::Quote { alert, blocks } => self.quote(ui, *alert, blocks),
            Block::List { start, items } => {
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        ui.add_space(4.0);
                    }
                    let marker = match (item.checked, start) {
                        (Some(true), _) => "☑".to_owned(),
                        (Some(false), _) => "☐".to_owned(),
                        (None, Some(start)) => format!("{}.", start.saturating_add(index as u64)),
                        (None, None) => "•".to_owned(),
                    };
                    ui.push_id(index, |ui| {
                        self.indented(ui, &marker, |painter, ui| painter.blocks(ui, &item.blocks));
                    });
                }
            }
            Block::Footnote { label, blocks } => {
                self.indented(ui, &format!("[{label}]"), |painter, ui| {
                    painter.blocks(ui, blocks)
                });
            }
            Block::Table {
                align,
                header,
                rows,
            } => self.table(ui, align, header, rows),
        }
    }

    fn heading(&mut self, ui: &mut Ui, heading: &Heading) {
        let size = match heading.level {
            1 => 32.0,
            2 => 25.0,
            3 => 21.0,
            4 => 18.0,
            _ => 16.0,
        };
        ui.add_space(size * 0.4);
        let color = rgb(theme(ui).heading(heading.level));
        self.inlines(ui, &heading.content, size, Some(color));
        if heading.level <= 2 {
            ui.add_space(4.0);
            ui.add(egui::Separator::default().spacing(2.0));
        }
    }

    fn quote(&mut self, ui: &mut Ui, alert: Option<Alert>, blocks: &[Block]) {
        let color = alert.map_or(ui.visuals().weak_text_color(), |alert| {
            rgb(theme(ui).alert(alert))
        });
        let indent = indent_for(ui, 16.0);
        let response = ui.horizontal_top(|ui| {
            ui.add_space(indent);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                if let Some(alert) = alert {
                    let title = RichText::new(self.strings.alert(alert)).color(color);
                    ui.label(title.variation("wght", 700.0));
                    ui.add_space(BLOCK_GAP / 2.0);
                }
                self.blocks(ui, blocks);
            });
        });
        let rect = response.response.rect;
        ui.painter()
            .vline(rect.left() + 2.0, rect.y_range(), Stroke::new(3.0, color));
    }

    fn indented(&mut self, ui: &mut Ui, marker: &str, add: impl FnOnce(&mut Self, &mut Ui)) {
        ui.horizontal_top(|ui| {
            let start = ui.cursor().left();
            ui.add(Label::new(marker).extend());
            let used = ui.cursor().left() - start;
            let indent = indent_for(ui, LIST_INDENT);
            ui.add_space((indent - used).max(6.0));
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                add(self, ui);
            });
        });
    }

    fn inlines(&mut self, ui: &mut Ui, content: &[Inline], size: f32, strong: Option<Color32>) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
            for inline in content {
                match inline {
                    Inline::Text { text, style, link } => {
                        let text = rich_text(ui, text, *style, size, strong);
                        match link {
                            Some(url) => {
                                if ui.link(text).on_hover_text(url).clicked() {
                                    self.clicked = Some(url.clone());
                                }
                            }
                            None => {
                                ui.label(text);
                            }
                        }
                    }
                    Inline::Image { url, alt } => self.image(ui, url, alt),
                    Inline::LineBreak => ui.end_row(),
                }
            }
        });
    }

    /// Remote images are shown as a link: opening a document must not contact
    /// a server on its own.
    fn image(&mut self, ui: &mut Ui, url: &str, alt: &str) {
        match links::local_path(url, self.base) {
            Some(path) => {
                let max_width = ui.max_rect().width();
                ui.add(
                    Image::from_uri(format!("file://{}", path.display()))
                        .alt_text(alt)
                        .fit_to_original_size(1.0)
                        .max_width(max_width),
                );
            }
            None => {
                let text = if alt.is_empty() { url } else { alt };
                let link = ui.link(format!("🖼 {text}")).on_hover_text(url);
                if link.clicked() {
                    self.clicked = Some(url.to_owned());
                }
            }
        }
    }

    fn table(
        &mut self,
        ui: &mut Ui,
        align: &[Align],
        header: &[Vec<Inline>],
        rows: &[Vec<Vec<Inline>>],
    ) {
        let size = TextStyle::Body.resolve(ui.style()).size;
        let pad = vec2(10.0, 5.0);
        let mut natural = vec![0.0f32; header.len()];
        let mut widths: Vec<Vec<f32>> = Vec::with_capacity(rows.len() + 1);
        for (row_index, row) in std::iter::once(header)
            .chain(rows.iter().map(Vec::as_slice))
            .enumerate()
        {
            let row_widths: Vec<f32> = row
                .iter()
                .map(|cell| natural_width(ui, cell, size, bold(ui, row_index)))
                .collect();
            for (column, width) in natural.iter_mut().zip(&row_widths) {
                *column = column.max(width.min(MAX_COLUMN_WIDTH));
            }
            widths.push(row_widths);
        }

        let border = ui.visuals().widgets.noninteractive.bg_stroke;
        let header_fill = ui.visuals().faint_bg_color;
        egui::ScrollArea::horizontal()
            .auto_shrink([true, true])
            .show(ui, |ui| {
                for (row_index, row) in std::iter::once(header)
                    .chain(rows.iter().map(Vec::as_slice))
                    .enumerate()
                {
                    let background = ui.painter().add(egui::Shape::Noop);
                    let response = ui.horizontal_top(|ui| {
                        for (column, cell) in row.iter().enumerate().take(natural.len()) {
                            let width = natural[column];
                            let slack = (width - widths[row_index][column]).max(0.0);
                            let shift = match align.get(column).copied().unwrap_or_default() {
                                Align::Left => 0.0,
                                Align::Center => slack / 2.0,
                                Align::Right => slack,
                            };
                            ui.allocate_ui_with_layout(
                                vec2(width + 2.0 * pad.x, 0.0),
                                Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(width + 2.0 * pad.x);
                                    ui.push_id((row_index, column), |ui| {
                                        ui.add_space(pad.y);
                                        ui.horizontal_top(|ui| {
                                            ui.add_space(pad.x + shift);
                                            ui.vertical(|ui| {
                                                // One spare point keeps rounding from
                                                // wrapping a cell that just fits.
                                                ui.set_width(width - shift + 1.0);
                                                let bold = bold(ui, row_index);
                                                self.inlines(ui, cell, size, bold);
                                            });
                                        });
                                        ui.add_space(pad.y);
                                    });
                                },
                            );
                        }
                    });
                    let rect = response.response.rect;
                    if row_index == 0 {
                        let fill = egui::Shape::rect_filled(rect, 0.0, header_fill);
                        ui.painter().set(background, fill);
                    }
                    ui.painter().hline(rect.x_range(), rect.bottom(), border);
                }
            });
    }
}

fn indent_for(ui: &Ui, wanted: f32) -> f32 {
    wanted.min((ui.available_width() - MIN_TEXT_WIDTH).max(4.0))
}

fn natural_width(ui: &Ui, content: &[Inline], size: f32, strong: Option<Color32>) -> f32 {
    let mut widest = 0.0f32;
    let mut line = 0.0;
    for inline in content {
        match inline {
            Inline::Text { text, style, .. } => {
                let text = rich_text(ui, text, *style, size, strong);
                let galley = egui::WidgetText::from(text).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    TextStyle::Body,
                );
                line += galley.size().x;
            }
            Inline::Image { .. } => line += MAX_COLUMN_WIDTH / 2.0,
            Inline::LineBreak => {
                widest = widest.max(line);
                line = 0.0;
            }
        }
    }
    widest.max(line)
}

/// `strong` makes the whole text bold, in that color.
fn rich_text(ui: &Ui, text: &str, style: Style, size: f32, strong: Option<Color32>) -> RichText {
    let mut rich = RichText::new(text).size(size);
    if style.code {
        rich = rich
            .font(FontId::monospace(size * 0.88))
            .color(rgb(theme(ui).inline_code))
            .background_color(ui.visuals().code.bg_color);
    } else if style.emphasis {
        rich = rich.family(crate::app::italic_family());
    }
    if strong.is_some() || style.strong {
        rich = rich.variation("wght", 700.0).strong();
    }
    if let Some(color) = strong.filter(|_| !style.code) {
        rich = rich.color(color);
    }
    if style.highlight {
        rich = rich.background_color(rgb(theme(ui).highlight));
    }
    if let Some(color) = style.color {
        let dark = ui.visuals().dark_mode;
        rich = rich.color(rgb(if dark { color.dark } else { color.light }));
    }
    if style.strikethrough {
        rich = rich.strikethrough();
    }
    rich
}

fn code_block(ui: &mut Ui, tokens: &[Token]) {
    egui::Frame::new()
        .fill(ui.visuals().code.bg_color)
        .corner_radius(6.0)
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::horizontal().show(ui, |ui| {
                let font = TextStyle::Monospace.resolve(ui.style());
                let mut job = LayoutJob::default();
                for token in tokens {
                    let color = token
                        .kind
                        .map_or(ui.visuals().text_color(), |kind| rgb(theme(ui).token(kind)));
                    job.append(&token.text, 0.0, TextFormat::simple(font.clone(), color));
                }
                ui.add(Label::new(job).extend());
            });
        });
}

/// The header row of a table is bold.
fn bold(ui: &Ui, row_index: usize) -> Option<Color32> {
    (row_index == 0).then(|| ui.visuals().strong_text_color())
}

fn theme(ui: &Ui) -> &'static Theme {
    Theme::get(ui.visuals().dark_mode)
}

fn rgb(color: u32) -> Color32 {
    let [_, r, g, b] = color.to_be_bytes();
    Color32::from_rgb(r, g, b)
}
