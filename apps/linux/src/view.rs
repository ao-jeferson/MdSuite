//! Draws a document in one text view, so text can be selected across blocks and
//! GTK lays out only the part on screen.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;

use adw::prelude::*;
use gtk::{gdk, glib, pango};

use crate::page::{Band, Page};
use mdsuite_desktop::links;
use mdsuite_desktop::strings::Strings;
use mdsuite_desktop::theme::Theme;
use mdsuite_engine::{Align, Block, Document, Inline, ListItem, Style, Token};

const TEXT_WIDTH: i32 = 820;
const MARGIN: i32 = 24;
const INDENT: i32 = 28;
const MAX_PICTURE_WIDTH: i32 = TEXT_WIDTH - INDENT;

const CODE_PADDING: i32 = 12;
/// Tables built before the document is shown.
const READY_TABLES: usize = 40;
/// Characters around a heading where tables are built before going there.
const NEAR: i32 = 8000;

type Follow = Rc<dyn Fn(&str)>;

pub struct DocumentView {
    pub widget: gtk::ScrolledWindow,
    text: Page,
    links: Rc<RefCell<Vec<Link>>>,
    headings: RefCell<Vec<(String, gtk::TextMark)>>,
    tables: Rc<Tables>,
}

/// A link and the characters it covers.
struct Link {
    start: i32,
    end: i32,
    url: String,
}

impl DocumentView {
    pub fn new(follow: impl Fn(&str) + 'static) -> Self {
        let text: Page = glib::Object::builder()
            .property("editable", false)
            .property("cursor-visible", false)
            .property("wrap-mode", gtk::WrapMode::WordChar)
            .property("top-margin", MARGIN)
            .property("bottom-margin", MARGIN * 2)
            .build();
        text.add_css_class("document");
        let widget = gtk::ScrolledWindow::builder()
            .child(&text)
            .vexpand(true)
            .hexpand(true)
            .build();
        // Keep lines at a comfortable length in a wide window.
        let page = text.clone();
        widget.hadjustment().connect_page_size_notify(move |width| {
            let margin = ((width.page_size() as i32 - TEXT_WIDTH) / 2).max(MARGIN);
            if page.left_margin() != margin {
                page.set_left_margin(margin);
                page.set_right_margin(margin);
            }
        });

        let links: Rc<RefCell<Vec<Link>>> = Rc::default();
        let follow: Follow = Rc::new(follow);
        let click = gtk::GestureClick::new();
        let (page, found, open) = (text.clone(), links.clone(), follow.clone());
        click.connect_released(move |_, _, x, y| {
            if page.buffer().has_selection() {
                return;
            }
            let url = link_at(&page, &found.borrow(), x, y);
            if let Some(url) = url {
                open(&url);
            }
        });
        text.add_controller(click);
        let motion = gtk::EventControllerMotion::new();
        let (page, found, over) = (text.clone(), links.clone(), Cell::new(false));
        motion.connect_motion(move |_, x, y| {
            let is_link = link_at(&page, &found.borrow(), x, y).is_some();
            if over.replace(is_link) != is_link {
                page.set_cursor_from_name(Some(if is_link { "pointer" } else { "text" }));
            }
        });
        text.add_controller(motion);
        let tables = Rc::new(Tables {
            text: text.clone(),
            follow,
            waiting: RefCell::default(),
            is_scheduled: Cell::new(false),
        });
        let near = Rc::downgrade(&tables);
        let schedule = move || {
            if let Some(tables) = near.upgrade() {
                tables.schedule();
            }
        };
        let scroll = widget.vadjustment();
        let changed = schedule.clone();
        scroll.connect_value_changed(move |_| schedule());
        scroll.connect_changed(move |_| changed());
        Self {
            widget,
            text,
            links,
            headings: RefCell::default(),
            tables,
        }
    }

    pub fn show(&self, document: &Document, folder: &Path, strings: &Strings, dark: bool) {
        let buffer = gtk::TextBuffer::new(None);
        let mut writer = Writer {
            tags: Tags::new(&buffer, dark),
            theme: Theme::get(dark),
            dark,
            folder,
            strings,
            pending: String::new(),
            length: 0,
            written: 0,
            spans: Vec::new(),
            links: Vec::new(),
            headings: Vec::new(),
            pictures: Vec::new(),
            tables: VecDeque::new(),
            bands: Vec::new(),
            buffer: &buffer,
        };
        writer.blocks(&document.blocks, &Place::default());
        writer.flush();
        let (links, headings) = (writer.links, writer.headings);
        let (pictures, mut tables) = (writer.pictures, writer.tables);
        self.text.set_bands(writer.bands);
        // The view shows the cursor, which text added at the end pushes along.
        buffer.place_cursor(&buffer.start_iter());
        self.text.set_buffer(Some(&buffer));
        for (widget, anchor) in pictures {
            self.text.add_child_at_anchor(&widget, &anchor);
        }
        let later = tables.split_off(tables.len().min(READY_TABLES));
        for (table, anchor) in tables {
            self.tables.add(&table, &anchor);
        }
        *self.tables.waiting.borrow_mut() = later.into();
        *self.links.borrow_mut() = links;
        *self.headings.borrow_mut() = headings
            .into_iter()
            .map(|(id, offset)| {
                let start = buffer.iter_at_offset(offset);
                (id, buffer.create_mark(None, &start, true))
            })
            .collect();
    }

    pub fn scroll_to_heading(&self, id: &str) -> bool {
        let headings = self.headings.borrow();
        let found = headings
            .iter()
            .find(|(heading, _)| heading == id)
            .or_else(|| headings.iter().find(|(h, _)| h.eq_ignore_ascii_case(id)));
        if let Some((_, mark)) = found {
            // A table that appears later would push the heading away.
            let offset = self.text.buffer().iter_at_mark(mark).offset();
            self.tables.build(offset - NEAR, offset + NEAR);
            self.text.scroll_to_mark(mark, 0.0, true, 0.0, 0.0);
        }
        found.is_some()
    }

    /// The first character on screen.
    pub fn position(&self) -> i32 {
        let top = self.text.visible_rect().y();
        self.text.line_at_y(top).0.offset()
    }

    pub fn set_position(&self, offset: i32) {
        if offset == 0 {
            // A mark would leave out the margin above the first line.
            self.widget.vadjustment().set_value(0.0);
            return;
        }
        let buffer = self.text.buffer();
        let mark = buffer.create_mark(None, &buffer.iter_at_offset(offset), true);
        self.text.scroll_to_mark(&mark, 0.0, true, 0.0, 0.0);
    }
}

fn link_at(text: &Page, links: &[Link], x: f64, y: f64) -> Option<String> {
    let (x, y) = text.window_to_buffer_coords(gtk::TextWindowType::Widget, x as i32, y as i32);
    let offset = text.iter_at_location(x, y)?.offset();
    let index = links.partition_point(|link| link.end <= offset);
    let link = links.get(index)?;
    (link.start <= offset).then(|| link.url.clone())
}

struct Tags {
    table: gtk::TextTagTable,
}

impl Tags {
    fn new(buffer: &gtk::TextBuffer, dark: bool) -> Self {
        let tags = Self {
            table: buffer.tag_table(),
        };
        let theme = Theme::get(dark);
        // A tag added later wins over the ones before it.
        tags.get("body", |tag| {
            tag.set_pixels_above_lines(4);
            tag.set_pixels_below_lines(8);
            tag.set_pixels_inside_wrap(4);
        });
        tags.get("tight", |tag| {
            tag.set_pixels_above_lines(2);
            tag.set_pixels_below_lines(2);
        });
        tags.get("block", |tag| {
            tag.set_family(Some("monospace"));
            tag.set_scale(0.9);
            tag.set_pixels_above_lines(0);
            tag.set_pixels_below_lines(0);
            tag.set_pixels_inside_wrap(0);
            tag.set_accumulative_margin(true);
            tag.set_left_margin(CODE_PADDING);
            tag.set_right_margin(CODE_PADDING);
        });
        for (level, scale) in [1.9, 1.5, 1.25, 1.1, 1.0, 0.95].into_iter().enumerate() {
            let level = level as u8 + 1;
            tags.get(&format!("heading{level}"), |tag| {
                tag.set_scale(scale);
                tag.set_weight(700);
                tag.set_pixels_above_lines(if level < 3 { 22 } else { 14 });
                tag.set_pixels_below_lines(8);
                tag.set_foreground_rgba(Some(&rgba(theme.heading(level))));
            });
        }
        tags.get("link", |tag| {
            tag.set_foreground_rgba(Some(&rgba(link_color(dark))));
            tag.set_underline(pango::Underline::Single);
        });
        tags.get("code", |tag| {
            tag.set_family(Some("monospace"));
            tag.set_scale(0.92);
            tag.set_foreground_rgba(Some(&rgba(theme.inline_code)));
            tag.set_background_rgba(Some(&code_background(dark)));
        });
        tags.get("strong", |tag| tag.set_weight(700));
        tags.get("emphasis", |tag| tag.set_style(pango::Style::Italic));
        tags.get("strike", |tag| tag.set_strikethrough(true));
        tags.get("highlight", |tag| {
            tag.set_background_rgba(Some(&rgba(theme.highlight)));
        });
        tags.get("muted", |tag| {
            tag.set_foreground_rgba(Some(&rgba(if dark { 0x9198a1 } else { 0x59636e })));
        });
        tags
    }

    /// The tag with this name, made the first time it is needed.
    fn get(&self, name: &str, set: impl FnOnce(&gtk::TextTag)) -> gtk::TextTag {
        self.table.lookup(name).unwrap_or_else(|| {
            let tag = gtk::TextTag::new(Some(name));
            set(&tag);
            self.table.add(&tag);
            tag
        })
    }

    fn color(&self, rgb: u32) -> gtk::TextTag {
        self.get(&format!("color{rgb:06x}"), |tag| {
            tag.set_foreground_rgba(Some(&rgba(rgb)));
        })
    }
}

fn rgba(rgb: u32) -> gdk::RGBA {
    let part = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    gdk::RGBA::new(part(16), part(8), part(0), 1.0)
}

fn code_background(dark: bool) -> gdk::RGBA {
    match dark {
        true => gdk::RGBA::new(1.0, 1.0, 1.0, 0.07),
        false => gdk::RGBA::new(0.0, 0.0, 0.0, 0.05),
    }
}

fn link_color(dark: bool) -> u32 {
    if dark {
        0x4493f8
    } else {
        0x0969da
    }
}

/// Where a block sits.
#[derive(Clone, Copy, Default)]
struct Place {
    depth: i32,
    /// Inside a list whose items are close together.
    tight: bool,
}

struct Writer<'a> {
    buffer: &'a gtk::TextBuffer,
    tags: Tags,
    theme: &'static Theme,
    dark: bool,
    folder: &'a Path,
    strings: &'a Strings,
    /// Text that is not in the buffer yet. Few large inserts are much faster.
    pending: String,
    /// Characters so far, and the part of them that is in the buffer.
    length: i32,
    written: i32,
    spans: Vec<(i32, i32, gtk::TextTag)>,
    links: Vec<Link>,
    headings: Vec<(String, i32)>,
    pictures: Vec<(gtk::Widget, gtk::TextChildAnchor)>,
    tables: VecDeque<(Table, gtk::TextChildAnchor)>,
    bands: Vec<Band>,
}

impl Writer<'_> {
    fn push(&mut self, text: &str) {
        self.pending.push_str(text);
        self.length += text.chars().count() as i32;
    }

    fn tag(&mut self, start: i32, tag: gtk::TextTag) {
        if start < self.length {
            self.spans.push((start, self.length, tag));
        }
    }

    fn named(&mut self, start: i32, name: &str) {
        let tag = self.tags.get(name, |_| {});
        self.tag(start, tag);
    }

    fn flush(&mut self) {
        self.buffer
            .insert(&mut self.buffer.end_iter(), &self.pending);
        self.pending.clear();
        self.written = self.length;
        for (start, end, tag) in self.spans.drain(..) {
            let start = self.buffer.iter_at_offset(start);
            self.buffer
                .apply_tag(&tag, &start, &self.buffer.iter_at_offset(end));
        }
    }

    fn widget(&mut self, widget: impl IsA<gtk::Widget>) {
        let anchor = self.anchor();
        self.pictures.push((widget.upcast(), anchor));
    }

    fn anchor(&mut self) -> gtk::TextChildAnchor {
        self.flush();
        let anchor = self.buffer.create_child_anchor(&mut self.buffer.end_iter());
        self.length += 1;
        anchor
    }

    /// End a paragraph that began at `start` and place it.
    fn end(&mut self, start: i32, place: &Place, hanging: bool) {
        self.push("\n");
        self.place(start, place, hanging);
    }

    fn place(&mut self, start: i32, place: &Place, hanging: bool) {
        // The margin of a tag replaces the one of the view, which changes with
        // the window, so the distance is added to it.
        let depth = place.depth;
        if depth > 0 {
            let tag = self.tags.get(&format!("depth{depth}-{hanging}"), |tag| {
                tag.set_accumulative_margin(true);
                tag.set_left_margin(depth * INDENT);
                if hanging {
                    tag.set_indent(-INDENT);
                    let mut tabs = pango::TabArray::new(1, true);
                    tabs.set_tab(0, pango::TabAlign::Left, INDENT);
                    tag.set_tabs(Some(&tabs));
                }
            });
            self.tag(start, tag);
        }
    }

    fn blocks(&mut self, blocks: &[Block], place: &Place) {
        for block in blocks {
            self.block(block, place);
        }
    }

    fn block(&mut self, block: &Block, place: &Place) {
        let start = self.length;
        match block {
            Block::Heading(heading) => {
                self.headings.push((heading.id.clone(), start));
                self.inlines(&heading.content);
                self.end(start, place, false);
                self.named(start, "body");
                self.named(start, &format!("heading{}", heading.level.clamp(1, 6)));
            }
            Block::Paragraph(content) => self.paragraph(content, place, None),
            Block::Code { tokens, .. } | Block::Html(tokens) => self.code(tokens, place),
            Block::Quote { alert, blocks } => {
                let color = alert.map(|alert| self.theme.alert(alert));
                let muted = if self.dark { 0x9198a1 } else { 0x59636e };
                let place = Place {
                    depth: place.depth + 1,
                    ..*place
                };
                if let (Some(alert), Some(color)) = (alert, color) {
                    self.push(self.strings.alert(*alert));
                    self.end(start, &place, false);
                    self.named(start, "body");
                    self.named(start, "strong");
                    let color = self.tags.color(color);
                    self.tag(start, color);
                }
                self.blocks(blocks, &place);
                self.bands.push(Band {
                    start,
                    end: self.length,
                    indent: (place.depth - 1) * INDENT,
                    color: rgba(color.unwrap_or(muted)),
                    is_quote: true,
                });
                self.gap(&place);
            }
            Block::List { start, items } => {
                self.list(*start, items, place);
                if place.depth == 0 {
                    self.gap(place);
                }
            }
            Block::Table {
                align,
                header,
                rows,
            } => {
                let table = self.table(align, header, rows);
                let anchor = self.anchor();
                self.tables.push_back((table, anchor));
                self.end(start, place, false);
                self.named(start, "body");
            }
            Block::Footnote { label, blocks } => {
                let place = Place {
                    depth: place.depth + 1,
                    ..*place
                };
                self.item(&format!("{label}."), blocks, &place);
            }
            Block::Rule => {
                let line = gtk::Separator::new(gtk::Orientation::Horizontal);
                line.set_size_request(TEXT_WIDTH / 2, -1);
                self.widget(line);
                self.end(start, place, false);
                self.named(start, "body");
            }
        }
    }

    fn paragraph(&mut self, content: &[Inline], place: &Place, marker: Option<&str>) {
        let start = self.length;
        if let Some(marker) = marker {
            self.push(marker);
            self.named(start, "muted");
            self.push("\t");
        }
        self.inlines(content);
        self.end(start, place, marker.is_some());
        self.named(start, "body");
        if place.tight {
            self.named(start, "tight");
        }
    }

    fn list(&mut self, first: Option<u64>, items: &[ListItem], place: &Place) {
        let is_short = |item: &ListItem| {
            let mut blocks = item.blocks.iter();
            matches!(blocks.next(), Some(Block::Paragraph(_)) | None)
                && blocks.all(|block| matches!(block, Block::List { .. }))
        };
        let place = Place {
            depth: place.depth + 1,
            tight: items.iter().all(is_short),
        };
        for (index, item) in items.iter().enumerate() {
            let marker = match (item.checked, first) {
                (Some(true), _) => "☑".to_owned(),
                (Some(false), _) => "☐".to_owned(),
                (None, Some(first)) => format!("{}.", first.saturating_add(index as u64)),
                (None, None) => "•".to_owned(),
            };
            self.item(&marker, &item.blocks, &place);
        }
    }

    fn item(&mut self, marker: &str, blocks: &[Block], place: &Place) {
        match blocks.split_first() {
            Some((Block::Paragraph(content), rest)) => {
                self.paragraph(content, place, Some(marker));
                self.blocks(rest, place);
            }
            _ => {
                self.paragraph(&[], place, Some(marker));
                self.blocks(blocks, place);
            }
        }
    }

    fn code(&mut self, tokens: &[Token], place: &Place) {
        self.gap(place);
        let start = self.length;
        let mut colors = Vec::new();
        for token in tokens {
            let start = self.length;
            self.push(&token.text);
            if let Some(kind) = token.kind {
                colors.push((start, self.length, self.theme.token(kind)));
            }
        }
        if !self.pending.ends_with('\n') || self.length == start {
            self.push("\n");
        }
        self.place(start, place, false);
        self.named(start, "block");
        for (start, end, color) in colors {
            let color = self.tags.color(color);
            self.spans.push((start, end, color));
        }
        self.bands.push(Band {
            start,
            end: self.length,
            indent: place.depth * INDENT,
            color: code_background(self.dark),
            is_quote: false,
        });
        self.gap(place);
    }

    /// A little space after a block.
    fn gap(&mut self, place: &Place) {
        let start = self.length;
        self.push("\n");
        self.place(start, place, false);
        let tag = self.tags.get("gap", |tag| {
            tag.set_scale(0.4);
            tag.set_pixels_above_lines(0);
            tag.set_pixels_below_lines(0);
        });
        self.tag(start, tag);
    }

    fn inlines(&mut self, content: &[Inline]) {
        for inline in content {
            let start = self.length;
            match inline {
                // A new line inside the paragraph, without its spacing.
                Inline::LineBreak => self.push("\u{2028}"),
                Inline::Image { url, alt } => match self.picture(url, alt) {
                    Some(picture) => self.widget(picture),
                    None => {
                        self.push(if alt.is_empty() { url } else { alt });
                        self.named(start, "emphasis");
                        self.named(start, "muted");
                    }
                },
                Inline::Text { text, style, link } => {
                    self.push(text);
                    self.style(start, style);
                    if let Some(url) = link {
                        self.named(start, "link");
                        self.links.push(Link {
                            start,
                            end: self.length,
                            url: url.clone(),
                        });
                    }
                }
            }
        }
    }

    fn style(&mut self, start: i32, style: &Style) {
        for (on, name) in [
            (style.strong, "strong"),
            (style.emphasis, "emphasis"),
            (style.strikethrough, "strike"),
            (style.code, "code"),
            (style.highlight, "highlight"),
        ] {
            if on {
                self.named(start, name);
            }
        }
        if let Some(color) = style.color {
            let rgb = if self.dark { color.dark } else { color.light };
            let color = self.tags.color(rgb);
            self.tag(start, color);
        }
    }

    /// A local picture. Remote ones are never fetched without asking.
    fn picture(&self, url: &str, alt: &str) -> Option<gtk::Picture> {
        let path = links::local_path(url, self.folder)?;
        let texture = gdk::Texture::from_filename(path).ok()?;
        let width = texture.width().min(MAX_PICTURE_WIDTH);
        let height = i64::from(texture.height()) * i64::from(width) / i64::from(texture.width());
        let picture = gtk::Picture::for_paintable(&texture);
        picture.set_size_request(width, height as i32);
        picture.set_alternative_text(Some(alt));
        picture.set_tooltip_text(Some(alt).filter(|alt| !alt.is_empty()));
        Some(picture)
    }

    fn table(&self, align: &[Align], header: &[Vec<Inline>], rows: &[Vec<Vec<Inline>>]) -> Table {
        let markup = |row: &[Vec<Inline>]| row.iter().map(|cell| self.markup(cell)).collect();
        let positions = align.iter().map(|align| match align {
            Align::Left => 0.0,
            Align::Center => 0.5,
            Align::Right => 1.0,
        });
        Table {
            positions: positions.collect(),
            rows: std::iter::once(header)
                .chain(rows.iter().map(Vec::as_slice))
                .map(markup)
                .collect(),
        }
    }

    fn markup(&self, content: &[Inline]) -> String {
        let escape = |text: &str| glib::markup_escape_text(text).to_string();
        let color = |rgb: u32| format!("#{rgb:06x}");
        let mut out = String::new();
        for inline in content {
            match inline {
                Inline::LineBreak => out.push('\n'),
                Inline::Image { url, alt } => {
                    let text = if alt.is_empty() { url } else { alt };
                    out += &format!("<i>{}</i>", escape(text));
                }
                Inline::Text { text, style, link } => {
                    let mut span = String::from("<span");
                    if style.strong {
                        span += " weight=\"bold\"";
                    }
                    if style.emphasis {
                        span += " style=\"italic\"";
                    }
                    if style.strikethrough {
                        span += " strikethrough=\"true\"";
                    }
                    if style.code {
                        span += " face=\"monospace\"";
                    }
                    if style.highlight {
                        span += &format!(" background=\"{}\"", color(self.theme.highlight));
                    }
                    let author = style
                        .color
                        .map(|c| if self.dark { c.dark } else { c.light });
                    let code = style.code.then_some(self.theme.inline_code);
                    if let Some(rgb) = author.or(code) {
                        span += &format!(" foreground=\"{}\"", color(rgb));
                    }
                    let text = format!("{span}>{}</span>", escape(text));
                    out += &match link {
                        Some(url) => format!("<a href=\"{}\">{text}</a>", escape(url)),
                        None => text,
                    };
                }
            }
        }
        out
    }
}

/// The first row is the header. Each cell is Pango markup.
struct Table {
    positions: Vec<f32>,
    rows: Vec<Vec<String>>,
}

/// Tables are made of many widgets, so in a document with a lot of them the
/// rest are built as the reader comes near.
struct Tables {
    text: Page,
    follow: Follow,
    waiting: RefCell<Vec<(Table, gtk::TextChildAnchor)>>,
    is_scheduled: Cell<bool>,
}

impl Tables {
    /// Widgets cannot be added while the view is being laid out.
    fn schedule(self: &Rc<Self>) {
        if self.waiting.borrow().is_empty() || self.is_scheduled.replace(true) {
            return;
        }
        let tables = self.clone();
        glib::idle_add_local_once(move || {
            tables.is_scheduled.set(false);
            tables.build_near();
        });
    }

    fn build_near(&self) {
        let shown = self.text.visible_rect();
        let page = shown.height();
        let first = self.text.line_at_y(shown.y() - page).0.offset();
        let last = self.text.line_at_y(shown.y() + 2 * page).0.offset();
        self.build(first, last);
    }

    /// Build the waiting tables between two characters.
    fn build(&self, first: i32, last: i32) {
        let buffer = self.text.buffer();
        let mut waiting = self.waiting.borrow_mut();
        let offset = |anchor: &gtk::TextChildAnchor| buffer.iter_at_child_anchor(anchor).offset();
        let start = waiting.partition_point(|(_, anchor)| offset(anchor) < first);
        let end = waiting.partition_point(|(_, anchor)| offset(anchor) <= last);
        let near: Vec<_> = waiting.drain(start..end.max(start)).collect();
        drop(waiting);
        for (table, anchor) in near {
            self.add(&table, &anchor);
        }
    }

    fn add(&self, table: &Table, anchor: &gtk::TextChildAnchor) {
        self.text.add_child_at_anchor(&self.grid(table), anchor);
    }

    fn grid(&self, table: &Table) -> gtk::Grid {
        let grid = gtk::Grid::builder().css_classes(["table"]).build();
        let columns = table.positions.len().max(1) as i32;
        let limit = (96 / columns).max(12);
        for (y, cells) in table.rows.iter().enumerate() {
            for (x, cell) in cells.iter().enumerate() {
                let label = gtk::Label::builder()
                    .label(cell)
                    .use_markup(true)
                    .selectable(true)
                    .focusable(false)
                    .wrap(true)
                    .wrap_mode(pango::WrapMode::WordChar)
                    .xalign(table.positions.get(x).copied().unwrap_or(0.0))
                    .yalign(0.0)
                    .build();
                let length = label.text().chars().count() as i32;
                label.set_width_chars(length.min(limit));
                label.set_max_width_chars(limit);
                if y == 0 {
                    label.add_css_class("header");
                }
                let follow = self.follow.clone();
                label.connect_activate_link(move |_, url| {
                    follow(url);
                    glib::Propagation::Stop
                });
                grid.attach(&label, x as i32, y as i32, 1, 1);
            }
        }
        grid
    }
}
