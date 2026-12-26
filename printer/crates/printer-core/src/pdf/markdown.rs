//! Writes the pieces of the pages as Markdown.

use super::layout::{for_each_segment, Piece};
use super::repair::UNKNOWN;
use super::text::{Segment, Span};

enum Block {
    Heading {
        size: f64,
        text: String,
    },
    /// Already written, except for the picture folder.
    Text(String),
    Item {
        level: usize,
        marker: String,
        text: String,
    },
    Code(Vec<String>),
    Picture(usize),
}

pub struct Writer {
    body_size: f64,
    /// Bold says nothing in a document that is all bold.
    has_bold_headings: bool,
    /// Words are split at the end of a line, as in a book.
    splits_words: bool,
    blocks: Vec<Block>,
    quoted: Vec<bool>,
    /// The last block is a paragraph that stopped at the end of its column.
    runs_on: bool,
}

/// Text that is still being joined from its lines.
struct Open {
    kind: OpenKind,
    lines: Vec<Segment>,
    /// Right side of the column, to tell a full line from a broken one.
    right: f64,
}

enum OpenKind {
    Paragraph,
    Heading(f64),
    Item { level: usize, marker: String },
}

impl Writer {
    pub fn new(pages: &[Vec<Piece>]) -> Self {
        let mut sizes: Vec<(i64, usize)> = Vec::new();
        let (mut bold, mut letters) = (0, 0);
        let (mut lines, mut split) = (0, 0);
        for_each_segment(pages.iter().flatten(), &mut |segment| {
            let count = segment.text().chars().count();
            let size = (segment.size * 2.0).round() as i64;
            match sizes.iter_mut().find(|(known, _)| *known == size) {
                Some((_, total)) => *total += count,
                None => sizes.push((size, count)),
            }
            letters += count;
            lines += 1;
            split += usize::from(ends_split(&segment.text()));
            bold += if segment.is_bold() { count } else { 0 };
        });
        let body = sizes.iter().max_by_key(|(_, count)| *count);
        Self {
            body_size: body.map_or(10.0, |(size, _)| *size as f64 / 2.0),
            has_bold_headings: bold * 5 < letters * 2,
            splits_words: split >= 3 && split * 30 >= lines,
            blocks: Vec::new(),
            quoted: Vec::new(),
            runs_on: false,
        }
    }

    fn push(&mut self, block: Block, quoted: bool) {
        self.runs_on = false;
        self.blocks.push(block);
        self.quoted.push(quoted);
    }

    pub fn pieces(&mut self, pieces: Vec<Piece>) {
        let mut right = f64::MIN;
        for piece in &pieces {
            if let Piece::Line(line) = piece {
                right = line
                    .iter()
                    .map(|segment| segment.rect.x1)
                    .fold(right, f64::max);
            }
        }
        let mut open: Option<Open> = None;
        let mut list: Vec<f64> = Vec::new();
        let mut code: Vec<Segment> = Vec::new();
        let mut pieces = pieces.into_iter().peekable();
        while let Some(piece) = pieces.next() {
            let mut line = match piece {
                Piece::Line(line) => line,
                other => {
                    self.close(&mut open);
                    self.close_code(&mut code);
                    list.clear();
                    self.other(other, &mut pieces);
                    continue;
                }
            };
            if line.iter().all(Segment::is_mono) {
                self.close(&mut open);
                code.push(join(line));
                continue;
            }
            self.close_code(&mut code);
            if line.len() > 1 && line[0].bullet.is_none() && marker(&line[0].text()).is_none() {
                let mut rows = vec![line];
                while let Some(Piece::Line(next)) = pieces.next_if(
                    |next| matches!(next, Piece::Line(next) if continues_table(&rows, next)),
                ) {
                    rows.push(next);
                }
                // A last line with one stretch may be the text after the table.
                if let Some(table) = aligned_table(&rows) {
                    self.close(&mut open);
                    list.clear();
                    let quoted = rows[0][0].quoted;
                    self.push(Block::Text(table_text(table)), quoted);
                    continue;
                }
                for row in rows {
                    // Wide spaces, as in text that fills the column.
                    let is_text = row.windows(2).all(|pair| {
                        pair[1].rect.x0 - pair[0].rect.x1 < pair[0].size * 1.6
                            && pair[0].is_bold() == pair[1].is_bold()
                    });
                    if is_text && !row.iter().all(Segment::is_mono) {
                        self.line(join(row), None, right, &mut open, &mut list);
                    } else {
                        self.close(&mut open);
                        self.split_line(row);
                        list.clear();
                    }
                }
                continue;
            }
            let bullet = line[0].bullet;
            let line = if line.len() == 1 {
                line.remove(0)
            } else {
                join(line)
            };
            self.line(line, bullet, right, &mut open, &mut list);
        }
        self.close(&mut open);
        self.close_code(&mut code);
    }

    fn line(
        &mut self,
        mut line: Segment,
        bullet: Option<f64>,
        right: f64,
        open: &mut Option<Open>,
        list: &mut Vec<f64>,
    ) {
        let start = bullet.unwrap_or(line.rect.x0);
        let is_title = line.is_bold() && self.heading_size(&line).is_some();
        let marker = if is_title && bullet.is_none() {
            None
        } else if bullet.is_some() {
            Some("-".to_owned())
        } else {
            let found = marker(&line.text()).or_else(|| next_number(&line.text(), open.as_ref()));
            found.map(|(marker, length)| {
                cut_start(&mut line, length);
                marker
            })
        };
        if let Some(marker) = marker {
            self.close(open);
            while list.last().is_some_and(|last| start < last - 8.0) {
                list.pop();
            }
            if list.last().is_none_or(|last| start > last + 8.0) {
                list.push(start);
            }
            *open = Some(Open {
                kind: OpenKind::Item {
                    level: list.len() - 1,
                    marker,
                },
                lines: vec![line],
                right,
            });
            return;
        }
        let heading = self.heading_size(&line);
        if let Some(open) = open {
            if open.continues(&line, heading) {
                open.lines.push(line);
                return;
            }
        }
        self.close(open);
        // A paragraph at the left of the list ends it.
        if list.first().is_some_and(|first| start <= first + 2.0) || heading.is_some() {
            list.clear();
        }
        *open = Some(Open {
            kind: heading.map_or(OpenKind::Paragraph, OpenKind::Heading),
            lines: vec![line],
            right,
        });
    }

    /// Stretches of one line with wide gaps, such as a title with a button.
    fn split_line(&mut self, mut line: Vec<Segment>) {
        let quoted = line[0].quoted;
        if let Some(size) = self.heading_size(&line[0]) {
            let title = line.remove(0);
            self.push(
                Block::Heading {
                    size,
                    text: heading_text(&[title]),
                },
                quoted,
            );
        }
        let texts: Vec<_> = line
            .iter()
            .map(|segment| spans_text(&segment.spans))
            .collect();
        self.push(Block::Text(texts.join(" ")), quoted);
    }

    fn other(&mut self, piece: Piece, rest: &mut std::iter::Peekable<std::vec::IntoIter<Piece>>) {
        match piece {
            Piece::Line(line) => self.split_line(line),
            Piece::Picture(picture) => self.push(Block::Picture(picture), false),
            Piece::Table(rows) => {
                let cell = |cell: Vec<Segment>| {
                    let spans = cell.into_iter().enumerate().flat_map(|(index, segment)| {
                        let mut spans = segment.spans;
                        if index > 0 {
                            spans[0].text.insert(0, ' ');
                        }
                        spans
                    });
                    spans.collect::<Vec<_>>()
                };
                let rows = rows
                    .into_iter()
                    .map(|row| row.into_iter().map(cell).collect());
                self.push(Block::Text(table_text(rows.collect())), false);
            }
            Piece::Group(group) => {
                // Cards with a picture and a name are the items of a list.
                let mut cards = vec![group];
                if is_small(&cards[0]) {
                    while let Some(Piece::Group(group)) =
                        rest.next_if(|next| matches!(next, Piece::Group(group) if is_small(group)))
                    {
                        cards.push(group);
                    }
                }
                if cards.len() < 3 {
                    cards.into_iter().for_each(|card| self.pieces(card));
                    return;
                }
                for card in cards {
                    let texts = card.iter().map(|piece| match piece {
                        Piece::Line(line) => {
                            let texts = line.iter().map(|segment| spans_text(&segment.spans));
                            texts.collect::<Vec<_>>().join(" ")
                        }
                        Piece::Picture(picture) => picture_text(*picture),
                        _ => String::new(),
                    });
                    self.push(
                        Block::Item {
                            level: 0,
                            marker: "-".into(),
                            text: texts.collect::<Vec<_>>().join(" "),
                        },
                        false,
                    );
                }
            }
        }
    }

    fn heading_size(&self, line: &Segment) -> Option<f64> {
        let text = line.text();
        let text = text.trim();
        let letters = text.chars().filter(|c| c.is_alphabetic()).count();
        let is_name = text.chars().count() <= 160 && letters * 2 >= text.chars().count();
        if !is_name || is_measure(text) {
            return None;
        }
        if line.size >= self.body_size * 1.15 {
            return Some(line.size);
        }
        let is_title = self.has_bold_headings
            && line.is_bold()
            && line.size >= self.body_size * 0.95
            && text.chars().count() <= 80
            && !text.ends_with(['.', ',', ';', ':', '!', '?']);
        is_title.then_some(line.size)
    }

    /// Join the lines of a paragraph. A line that ended early was broken on
    /// purpose, because the next word would have fit.
    fn lines_text(&self, lines: &[Segment], right: f64) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut spans: Vec<Span> = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            if index > 0 {
                let last = &lines[index - 1];
                let text = last.text();
                let room = right - last.rect.x1 - last.size * 0.4;
                let is_split = ends_split(&text);
                if (room > line.first_word && !is_split) || text.contains("....") {
                    parts.push(spans_text(&spans));
                    spans.clear();
                } else if let Some(span) = spans.last_mut() {
                    let goes_on = line.text().starts_with(char::is_lowercase);
                    if is_split && self.splits_words && goes_on {
                        span.text.pop();
                    } else if !is_split {
                        span.text.push(' ');
                    }
                }
            }
            spans.extend(line.spans.iter().cloned());
        }
        parts.push(spans_text(&spans));
        parts.join("\\\n")
    }

    fn close(&mut self, open: &mut Option<Open>) {
        let Some(open) = open.take() else { return };
        let quoted = open.lines[0].quoted;
        let block = match open.kind {
            OpenKind::Heading(size) => Block::Heading {
                size,
                text: heading_text(&open.lines),
            },
            OpenKind::Paragraph => {
                self.paragraph(open, quoted);
                return;
            }
            OpenKind::Item { level, marker } => Block::Item {
                level,
                marker,
                text: self.lines_text(&open.lines, open.right),
            },
        };
        self.push(block, quoted);
    }

    fn paragraph(&mut self, open: Open, quoted: bool) {
        let text = self.lines_text(&open.lines, open.right);
        let last = &open.lines[open.lines.len() - 1];
        let is_line = open.lines.len() > 1 || text.chars().count() > 40;
        let is_full = is_line && last.rect.x1 > open.right - last.size * 4.0;
        let runs_on = is_full && !text.ends_with(['.', ':', '!', '?', ';']);
        // The paragraph goes on in the next column or page.
        if self.runs_on && text.starts_with(char::is_lowercase) {
            if let Some(Block::Text(before)) = self.blocks.last_mut() {
                if ends_split(before) && self.splits_words {
                    before.pop();
                } else if !ends_split(before) {
                    before.push(' ');
                }
                before.push_str(&text);
                self.runs_on = runs_on;
                return;
            }
        }
        self.push(Block::Text(text), quoted);
        self.runs_on = runs_on;
    }

    fn close_code(&mut self, code: &mut Vec<Segment>) {
        if code.is_empty() {
            return;
        }
        let lines = std::mem::take(code);
        let text = spaced_lines(&lines);
        // The block goes on after a page break.
        if let (Some(Block::Code(last)), false) = (self.blocks.last_mut(), lines[0].quoted) {
            last.extend(text);
            return;
        }
        self.push(Block::Code(text), lines[0].quoted);
    }

    pub fn finish(self, title: Option<&str>, folder: Option<&str>) -> String {
        let mut sizes: Vec<f64> = Vec::new();
        let mut headings: Vec<f64> = Vec::new();
        for block in &self.blocks {
            if let Block::Heading { size, .. } = block {
                headings.push(*size);
            }
        }
        headings.sort_by(|a, b| b.total_cmp(a));
        for size in &headings {
            if sizes.last().is_none_or(|last| *size < last * 0.95) {
                sizes.push(*size);
            }
        }
        // One largest heading is the title of the document; several are sections.
        let has_title = sizes.first().is_some_and(|largest| {
            *largest > self.body_size * 1.3
                && headings
                    .iter()
                    .filter(|size| **size >= largest * 0.95)
                    .count()
                    == 1
        });
        let mut out = String::new();
        let title = title.map(str::trim).filter(|title| !title.is_empty());
        if let (Some(title), false) = (title, has_title) {
            out = format!("# {}", escape(title));
        }
        let first_level = if has_title { 1 } else { 2 };
        let mut last_marker: Option<&str> = None;
        let mut was_quoted = false;
        for (block, quoted) in self.blocks.iter().zip(&self.quoted) {
            let marker = match block {
                // Lists of another kind need a blank line between them.
                Block::Item {
                    level: 0, marker, ..
                } if marker == "-" => Some("-"),
                Block::Item { level: 0, .. } => Some("1."),
                Block::Item { .. } => last_marker.or(Some("-")),
                _ => None,
            };
            let text = match block {
                Block::Heading { size, text } => {
                    let level = sizes.iter().position(|known| *size >= known * 0.95);
                    let level = (level.unwrap_or(sizes.len()) + first_level).min(6);
                    format!("{} {text}", "#".repeat(level))
                }
                Block::Text(text) => text.clone(),
                Block::Item {
                    level,
                    marker,
                    text,
                } => {
                    let indent = "    ".repeat(*level);
                    let text = text.replace('\n', &format!("\n{indent}    "));
                    format!("{indent}{marker} {text}")
                }
                Block::Code(lines) => {
                    let code = lines.join("\n");
                    let fence = if code.contains("```") { "````" } else { "```" };
                    format!("{fence}\n{code}\n{fence}")
                }
                Block::Picture(picture) => picture_text(*picture),
            };
            let text = resolve_pictures(&text, folder);
            if text.trim().is_empty() {
                continue;
            }
            let text = if *quoted {
                let lines = text.lines().map(|line| format!("> {line}"));
                lines.collect::<Vec<_>>().join("\n")
            } else {
                text
            };
            if !out.is_empty() {
                out.push_str(
                    match (
                        marker.is_some() && marker == last_marker,
                        *quoted && was_quoted,
                    ) {
                        (true, _) => "\n",
                        (false, true) => "\n>\n",
                        (false, false) => "\n\n",
                    },
                );
            }
            out.push_str(text.trim_end());
            last_marker = marker;
            was_quoted = *quoted;
        }
        out.push('\n');
        out
    }
}

impl Open {
    fn continues(&self, line: &Segment, heading: Option<f64>) -> bool {
        let last = &self.lines[self.lines.len() - 1];
        let step = line.baseline - last.baseline;
        // Once the space between lines is known, more than that is a new paragraph.
        let usual = match self.lines.as_slice() {
            [.., before, last] => (last.baseline - before.baseline) * 1.2,
            _ => last.size * 1.9,
        };
        if step <= 0.0 || step > usual || line.quoted != last.quoted {
            return false;
        }
        if (line.size - last.size).abs() > last.size * 0.12 {
            return false;
        }
        match &self.kind {
            OpenKind::Heading(size) => heading.is_some_and(|own| (own - size).abs() < 0.6),
            OpenKind::Paragraph => heading.is_none(),
            OpenKind::Item { .. } => line.rect.x0 > self.lines[0].rect.x0 - 8.0,
        }
    }
}

fn is_small(group: &[Piece]) -> bool {
    let mut letters = 0;
    let mut lines = 0;
    for piece in group {
        match piece {
            Piece::Picture(_) => {}
            Piece::Line(line) => {
                lines += 1;
                letters += line
                    .iter()
                    .map(|part| part.text().chars().count())
                    .sum::<usize>();
            }
            _ => return false,
        }
    }
    lines <= 2 && letters <= 60 && group.len() <= 3
}

/// Join the stretches of one line, keeping the columns of code.
fn join(line: Vec<Segment>) -> Segment {
    let mut line = line.into_iter();
    let mut first = line.next().expect("a line has text");
    for next in line {
        let gap = (next.rect.x0 - first.rect.x1) / first.char_width.max(1.0);
        let spaces = if first.is_mono() {
            gap.round().max(1.0) as usize
        } else {
            1
        };
        if let Some(last) = first.spans.last_mut() {
            last.text.push_str(&" ".repeat(spaces));
        }
        first.rect.x1 = next.rect.x1;
        first.spans.extend(next.spans);
    }
    first
}

/// The Markdown marker of a list item, and how many characters it takes.
fn marker(text: &str) -> Option<(String, usize)> {
    let mut chars = text.chars();
    let first = chars.next()?;
    if "•◦▪▫‣●○■□–*-".contains(first) {
        let is_alone = chars.next().is_none_or(|next| next == ' ');
        return is_alone.then(|| ("-".to_owned(), 2.min(text.chars().count())));
    }
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    let mut rest = text.chars().skip(digits);
    let is_number = (1..=3).contains(&digits)
        && matches!(rest.next(), Some('.' | ')'))
        && rest.next().is_none_or(|next| next == ' ');
    is_number.then(|| {
        let marker = format!("{}.", &text[..digits]);
        (marker, (digits + 2).min(text.chars().count()))
    })
}

/// The number after the last one, where the print job does not say which it is.
fn next_number(text: &str, open: Option<&Open>) -> Option<(String, usize)> {
    let OpenKind::Item { marker, .. } = &open?.kind else {
        return None;
    };
    let number: u32 = marker.strip_suffix('.')?.parse().ok()?;
    let rest = text.strip_prefix(UNKNOWN)?;
    let has_mark = rest.starts_with(". ") || rest.starts_with(") ");
    has_mark.then(|| (format!("{}.", number + 1), 3))
}

fn cut_start(line: &mut Segment, mut length: usize) {
    while length > 0 && !line.spans.is_empty() {
        let span = &mut line.spans[0];
        let own = span.text.chars().count();
        if own <= length {
            length -= own;
            line.spans.remove(0);
        } else {
            span.text = span.text.chars().skip(length).collect();
            length = 0;
        }
    }
    if line.spans.is_empty() {
        line.spans.push(Span {
            text: String::new(),
            font: Default::default(),
            color: None,
            link: None,
        });
    }
}

/// "87%" and "0 Bytes/s" are values, however large they are printed.
fn is_measure(text: &str) -> bool {
    let is_number = text.starts_with(|c: char| c.is_ascii_digit());
    let word = text.split_whitespace().nth(1).unwrap_or("");
    let has_title = word.starts_with(char::is_uppercase) && word.chars().all(char::is_alphanumeric);
    is_number && !(has_title && word.chars().count() > 2)
}

// ---- Tables without lines ----

/// Move the rows at the end of a page to the next one, where their table goes
/// on, so that it is written whole.
pub fn join_tables(pages: &mut [Vec<Piece>]) {
    let is_row = |piece: &&Piece| matches!(piece, Piece::Line(line) if line.len() > 1);
    for index in 1..pages.len() {
        let (before, after) = pages.split_at_mut(index);
        let (before, after) = (&mut before[index - 1], &mut after[0]);
        let count = before.iter().rev().take_while(is_row).count();
        let first = before.len() - count;
        let mut rows: Vec<Vec<Segment>> = Vec::new();
        for piece in before[first..]
            .iter()
            .chain(after.iter().take_while(is_row))
        {
            if let Piece::Line(line) = piece {
                rows.push(line.clone());
            }
        }
        if count == 0 || rows.len() == count || columns(&rows).is_none() {
            continue;
        }
        // As if they were just above the first row of the page.
        let next = &rows[count][0];
        let step = next.baseline - next.size * 2.0 - rows[count - 1][0].baseline;
        let mut moved = before.split_off(first);
        for piece in &mut moved {
            if let Piece::Line(line) = piece {
                line.iter_mut().for_each(|segment| segment.baseline += step);
            }
        }
        after.splice(0..0, moved);
    }
}

/// The columns that the rows share, or `None` if they do not line up.
fn columns(rows: &[Vec<Segment>]) -> Option<Vec<(f64, f64)>> {
    let mut spans: Vec<(f64, f64)> = rows
        .iter()
        .flatten()
        .map(|segment| (segment.rect.x0, segment.rect.x1))
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut columns: Vec<(f64, f64)> = Vec::new();
    for (from, to) in spans {
        match columns.last_mut() {
            Some(last) if from <= last.1 + 3.0 => last.1 = last.1.max(to),
            _ => columns.push((from, to)),
        }
    }
    let is_apart = rows.iter().all(|row| {
        let mut used: Vec<_> = row
            .iter()
            .map(|segment| column_of(&columns, segment))
            .collect();
        used.dedup();
        used.len() == row.len()
    });
    (columns.len() >= 2 && is_apart).then_some(columns)
}

fn column_of(columns: &[(f64, f64)], segment: &Segment) -> usize {
    let at = segment.rect.x0;
    columns
        .iter()
        .rposition(|column| at >= column.0 - 0.1)
        .unwrap_or(0)
}

fn continues_table(rows: &[Vec<Segment>], next: &[Segment]) -> bool {
    let last = &rows[rows.len() - 1][0];
    if next[0].baseline - last.baseline > last.size * 3.5 || next[0].quoted != last.quoted {
        return false;
    }
    let mut all = rows.to_vec();
    all.push(next.to_vec());
    let Some(columns) = columns(&all) else {
        return false;
    };
    // Text under a cell goes on with it; text under the table fills the width.
    next.len() > 1
        || (column_of(&columns, &next[0]) > 0
            && next[0].baseline - last.baseline <= last.size * 1.9)
}

fn aligned_table(rows: &[Vec<Segment>]) -> Option<Vec<Vec<Vec<Span>>>> {
    let full = rows.iter().filter(|row| row.len() > 1).count();
    let columns = columns(rows)?;
    if full < 2 || (full == 2 && columns.len() < 3) {
        return None;
    }
    let mut table: Vec<Vec<Vec<Span>>> = Vec::new();
    for row in rows {
        if row.len() > 1 || table.is_empty() {
            table.push(vec![Vec::new(); columns.len()]);
        }
        let cells = table.last_mut()?;
        for segment in row {
            let cell = &mut cells[column_of(&columns, segment)];
            let mut spans = segment.spans.clone();
            if !cell.is_empty() {
                spans[0].text.insert(0, ' ');
            }
            cell.extend(spans);
        }
    }
    Some(table)
}

fn table_text(rows: Vec<Vec<Vec<Span>>>) -> String {
    let mut out = Vec::new();
    for (index, mut row) in rows.into_iter().enumerate() {
        if index == 0 {
            // The first row of a table is always bold.
            row.iter_mut()
                .flatten()
                .for_each(|span| span.font.bold = false);
        }
        let cells: Vec<_> = row
            .iter()
            .map(|cell| spans_text(cell).replace('|', "\\|").replace('\n', " "))
            .collect();
        out.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            out.push(format!("|{}", " --- |".repeat(cells.len())));
        }
    }
    out.join("\n")
}

// ---- Text ----

fn heading_text(lines: &[Segment]) -> String {
    let mut lines = lines.to_vec();
    for span in lines.iter_mut().flat_map(|line| &mut line.spans) {
        span.font.bold = false;
        span.color = None;
    }
    let spans = lines.into_iter().flat_map(|mut line| {
        if let Some(last) = line.spans.last_mut() {
            last.text.push(' ');
        }
        line.spans
    });
    spans_text(&spans.collect::<Vec<_>>()).replacen("\\.", ".", 1)
}

/// A letter and a hyphen at the end of a line.
fn ends_split(text: &str) -> bool {
    let text = text.strip_suffix(['-', '\u{2010}', '\u{ad}']);
    text.is_some_and(|text| text.ends_with(char::is_alphabetic))
}

fn spans_text(spans: &[Span]) -> String {
    let mut merged: Vec<Span> = Vec::new();
    for span in spans {
        match merged.last_mut() {
            Some(last)
                if (last.font, last.color, &last.link) == (span.font, span.color, &span.link) =>
            {
                last.text.push_str(&span.text)
            }
            _ => merged.push(span.clone()),
        }
    }
    let texts: Vec<_> = merged.iter().map(span_text).collect();
    start_escaped(texts.concat().trim())
}

fn span_text(span: &Span) -> String {
    // The dots between a title and its page number.
    let leaders = span.text.find("....").map(|start| {
        let end = span.text[start..].trim_start_matches(['.', ' ']);
        format!("{} … {end}", span.text[..start].trim_end())
    });
    let text = leaders.as_ref().unwrap_or(&span.text);
    let core = text.trim();
    if core.is_empty() {
        return text.clone();
    }
    let start = &text[..text.len() - text.trim_start().len()];
    let end = &text[text.trim_end().len()..];
    let mut text = if span.font.mono {
        let fence = if core.contains('`') { "``" } else { "`" };
        format!("{fence}{core}{fence}")
    } else {
        escape(core)
    };
    // Marks need a letter inside, or they are read as text.
    if core.chars().any(char::is_alphanumeric) && !span.font.mono {
        text = match (span.font.bold, span.font.italic) {
            (true, true) => format!("***{text}***"),
            (true, false) => format!("**{text}**"),
            (false, true) => format!("*{text}*"),
            (false, false) => text,
        };
    }
    if let Some(url) = &span.link {
        let needs_brackets = url.contains([' ', '(', ')', '<', '>']);
        text = if needs_brackets {
            format!("[{text}](<{}>)", url.replace(['<', '>'], ""))
        } else {
            format!("[{text}]({url})")
        };
    } else if let (Some(color), false) = (span.color, span.font.mono) {
        text = format!("<span style=\"color:#{color:06x}\">{text}</span>");
    }
    format!("{start}{text}{end}")
}

fn escape(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (index, c) in chars.iter().enumerate() {
        let next = chars.get(index + 1).copied().unwrap_or(' ');
        let last = if index > 0 { chars[index - 1] } else { ' ' };
        let has_meaning = match c {
            '\\' | '`' | '*' | '[' => true,
            '_' => !(last.is_alphanumeric() && next.is_alphanumeric()),
            '<' => next.is_alphabetic() || next == '/' || next == '!',
            '~' => next == '~',
            '&' => next == '#' || next.is_alphabetic(),
            _ => false,
        };
        if has_meaning {
            out.push('\\');
        }
        out.push(*c);
    }
    out
}

/// Escape what only means something at the start of a line.
fn start_escaped(text: &str) -> String {
    let hashes = text.chars().take_while(|c| *c == '#').count();
    let is_heading = (1..=6).contains(&hashes) && text[hashes..].starts_with(' ');
    let is_marked = text.starts_with('>') || text.starts_with("- ") || text.starts_with("+ ");
    if is_heading || is_marked {
        return format!("\\{text}");
    }
    match marker(text) {
        Some((number, _)) if number != "-" => {
            let digits = number.len() - 1;
            format!("{}\\{}", &text[..digits], &text[digits..])
        }
        _ => text.to_owned(),
    }
}

/// The folder is only known once the person chooses where to save.
fn picture_text(picture: usize) -> String {
    format!("\u{0}{picture}\u{0}")
}

fn resolve_pictures(text: &str, folder: Option<&str>) -> String {
    if !text.contains('\u{0}') {
        return text.to_owned();
    }
    let mut out = String::new();
    for (index, part) in text.split('\u{0}').enumerate() {
        match folder {
            _ if index % 2 == 0 => out.push_str(part),
            Some(folder) => {
                let number = part.parse::<usize>().map_or(0, |number| number + 1);
                out.push_str(&format!("![]({}/{number}.png)", encode(folder)));
            }
            None => {}
        }
    }
    out.replace("  ", " ")
}

fn encode(path: &str) -> String {
    let mut out = String::new();
    for c in path.chars() {
        match c {
            ' ' | '%' | '(' | ')' | '<' | '>' | '#' | '?' => {
                out.push_str(&format!("%{:02X}", c as u32))
            }
            _ => out.push(c),
        }
    }
    out
}

/// Lines with the spaces and the empty lines that they had on the page.
fn spaced_lines(lines: &[Segment]) -> Vec<String> {
    let left = lines
        .iter()
        .map(|line| line.rect.x0)
        .fold(f64::MAX, f64::min);
    let steps = lines
        .windows(2)
        .map(|pair| pair[1].baseline - pair[0].baseline);
    let step = steps.filter(|step| *step > 1.0).fold(f64::MAX, f64::min);
    let mut text: Vec<String> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            let skipped = (line.baseline - lines[index - 1].baseline) / step;
            let blank = (skipped.round() as i64 - 1).clamp(0, 3);
            text.extend((0..blank).map(|_| String::new()));
        }
        let indent = (line.rect.x0 - left) / line.char_width.max(1.0);
        text.push(format!(
            "{}{}",
            " ".repeat(indent.round() as usize),
            line.text()
        ));
    }
    text
}

/// The text of a page as it was printed.
pub fn plain(pieces: &[Piece]) -> String {
    let mut lines: Vec<Segment> = Vec::new();
    let mut out: Vec<String> = Vec::new();
    for piece in pieces {
        match piece {
            Piece::Line(line) => lines.push(join(line.clone())),
            other => {
                out.extend(spaced_lines(&std::mem::take(&mut lines)));
                match other {
                    Piece::Group(group) => out.push(plain(group)),
                    Piece::Table(rows) => out.extend(rows.iter().map(|row| {
                        let texts = row.iter().flatten().map(Segment::text);
                        texts.collect::<Vec<_>>().join(" ")
                    })),
                    _ => {}
                }
            }
        }
    }
    out.extend(spaced_lines(&lines));
    out.join("\n")
}
