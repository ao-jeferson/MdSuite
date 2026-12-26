//! Finds the reading order of a page: tables, cards, columns, and lines.

use hayro_interpret::kurbo::Rect;

use super::page::{Glyph, Page, Shape};
use super::text::{segments, Segment};

/// Lines, in points, this close are the same line of a table.
const SNAP: f64 = 2.5;
const MAX_EDGES: usize = 4000;

/// A piece of the page in reading order.
#[derive(Debug, Clone)]
pub enum Piece {
    /// The stretches of one line, from left to right.
    Line(Vec<Segment>),
    Table(Vec<Vec<Vec<Segment>>>),
    Picture(usize),
    /// What a card, a colored box, or a column holds.
    Group(Vec<Piece>),
}

#[derive(Debug, Clone)]
struct Item {
    rect: Rect,
    kind: Kind,
}

#[derive(Debug, Clone)]
enum Kind {
    Text(Segment),
    Piece(Piece),
}

impl Item {
    fn text(&self) -> Option<&Segment> {
        match &self.kind {
            Kind::Text(segment) => Some(segment),
            Kind::Piece(_) => None,
        }
    }
}

pub fn read(mut page: Page) -> Vec<Piece> {
    let mut items: Vec<Item> = Vec::new();
    for grid in grids(&page.shapes) {
        if let Some(table) = grid.take(&mut page) {
            items.push(Item {
                rect: grid.rect(),
                kind: Kind::Piece(Piece::Table(table)),
            });
        }
    }
    let boxes = boxes(&page);
    // The innermost box of a point; boxes are sorted from small to large.
    let home = |x: f64, y: f64| {
        boxes
            .iter()
            .position(|rect| rect.contains((x, y)))
            .unwrap_or(boxes.len())
    };
    let mut glyphs: Vec<Vec<Glyph>> = vec![Vec::new(); boxes.len() + 1];
    for glyph in std::mem::take(&mut page.glyphs) {
        let index = home(
            (glyph.x0 + glyph.x1) / 2.0,
            glyph.baseline - glyph.size * 0.3,
        );
        glyphs[index].push(glyph);
    }
    let mut contents: Vec<Vec<Item>> = vec![Vec::new(); boxes.len() + 1];
    for (index, glyphs) in glyphs.into_iter().enumerate() {
        for mut segment in segments(glyphs, &page.links) {
            mark(&mut segment, &page.shapes);
            contents[index].push(Item {
                rect: segment.rect,
                kind: Kind::Text(segment),
            });
        }
    }
    for picture in &page.pictures {
        // A picture behind everything is decoration.
        if picture.rect.area() > page.width * page.height * 0.6
            && contents.iter().any(|c| !c.is_empty())
        {
            continue;
        }
        let center = picture.rect.center();
        contents[home(center.x, center.y)].push(Item {
            rect: picture.rect,
            kind: Kind::Piece(Piece::Picture(picture.picture)),
        });
    }
    for item in items {
        let center = item.rect.center();
        contents[home(center.x, center.y)].push(item);
    }
    for (index, rect) in boxes.iter().enumerate() {
        let inside = std::mem::take(&mut contents[index]);
        if inside.is_empty() {
            continue;
        }
        let parent = boxes[index + 1..]
            .iter()
            .position(|outer| outer.contains(rect.center()))
            .map_or(boxes.len(), |position| index + 1 + position);
        contents[parent].push(Item {
            rect: *rect,
            kind: Kind::Piece(Piece::Group(order(inside))),
        });
    }
    order(contents.pop().unwrap_or_default())
}

/// Attach the bullet and the quote bar that are drawn beside a line.
fn mark(segment: &mut Segment, shapes: &[Shape]) {
    let (left, size) = (segment.rect.x0, segment.size);
    for Shape { rect, filled, .. } in shapes {
        let gap = left - rect.x1;
        if !(-1.0..=size * 3.0).contains(&gap) {
            continue;
        }
        let middle = rect.center().y;
        let is_dot = (0.12..=0.8).contains(&(rect.width() / size))
            && (rect.width() - rect.height()).abs() < 1.0;
        if is_dot && (segment.baseline - size * 0.8..segment.baseline).contains(&middle) {
            segment.bullet = Some(rect.x0);
        }
        let is_bar = *filled
            && (1.4..=7.0).contains(&rect.width())
            && rect.height() > size
            && rect.y0 <= segment.baseline - size * 0.3
            && rect.y1 >= segment.baseline - size * 0.3;
        segment.quoted |= is_bar;
    }
}

/// Cards and colored boxes that hold more than one thing, smallest first.
fn boxes(page: &Page) -> Vec<Rect> {
    let lines = segments(page.glyphs.clone(), &[]);
    let mut candidates: Vec<Rect> = Vec::new();
    for Shape { rect, .. } in &page.shapes {
        let is_page =
            rect.width() > page.width * 0.93 || rect.area() > page.width * page.height * 0.8;
        if is_page || rect.width() < 30.0 || rect.height() < 18.0 {
            continue;
        }
        let same = |other: &Rect| {
            (other.x0 - rect.x0).abs() < SNAP
                && (other.x1 - rect.x1).abs() < SNAP
                && (other.y0 - rect.y0).abs() < SNAP
                && (other.y1 - rect.y1).abs() < SNAP
        };
        if !candidates.iter().any(same) && candidates.len() < 1000 {
            candidates.push(*rect);
        }
    }
    let inside = |rect: &Rect| {
        let text = lines
            .iter()
            .filter(|line| rect.contains(line.rect.center()))
            .count();
        let pictures = &page.pictures;
        text + pictures
            .iter()
            .filter(|picture| rect.contains(picture.rect.center()))
            .count()
    };
    // Rows and cells that touch are the background of a table, not cards.
    let touches = |rect: &Rect| {
        candidates.iter().any(|other| {
            let same_columns =
                (other.x0 - rect.x0).abs() < SNAP && (other.x1 - rect.x1).abs() < SNAP;
            let same_rows = (other.y0 - rect.y0).abs() < SNAP && (other.y1 - rect.y1).abs() < SNAP;
            let near = |a: f64, b: f64| (a - b).abs() < 1.5;
            same_columns != same_rows
                && (same_columns && (near(other.y0, rect.y1) || near(other.y1, rect.y0))
                    || same_rows && (near(other.x0, rect.x1) || near(other.x1, rect.x0)))
        })
    };
    let mut boxes: Vec<Rect> = candidates
        .iter()
        .filter(|rect| !touches(rect) && inside(rect) >= 2)
        .copied()
        .collect();
    boxes.sort_by(|a, b| a.area().total_cmp(&b.area()));
    boxes
}

// ---- Reading order ----

fn order(items: Vec<Item>) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut bands = bands(items);
    while !bands.is_empty() {
        let count = prose_bands(&bands);
        if count == 0 {
            // Cards side by side stay together even if a strip crosses them.
            let mut band = bands.remove(0);
            while bands
                .first()
                .is_some_and(|next| is_side_by_side(&band, next))
            {
                band.extend(bands.remove(0));
            }
            band_pieces(band, &mut out);
            continue;
        }
        let run: Vec<Item> = bands.drain(..count).flatten().collect();
        let total = run.len();
        let mut columns = prose_columns(&run).unwrap_or_default();
        let after = below_columns(&mut columns, total);
        for column in columns {
            // Its own group, so a paragraph does not run into the next column.
            out.push(Piece::Group(order(column)));
        }
        out.extend(order(after));
    }
    out
}

/// How many bands from the first one are columns of running text. A line over
/// all the columns, such as a title, ends them.
fn prose_bands(bands: &[Vec<Item>]) -> usize {
    let mut run: Vec<Item> = Vec::new();
    let mut count = 0;
    for band in bands {
        run.extend(band.iter().cloned());
        if run.len() > 1 && column_parts(&run).len() < 2 {
            run.truncate(run.len() - band.len());
            break;
        }
        count += 1;
    }
    if prose_columns(&run).is_some() {
        count
    } else {
        0
    }
}

fn column_parts(items: &[Item]) -> Vec<Vec<Item>> {
    let mut sizes: Vec<f64> = items
        .iter()
        .filter_map(Item::text)
        .map(|text| text.size)
        .collect();
    sizes.sort_by(f64::total_cmp);
    let size = sizes.get(sizes.len() / 2).copied().unwrap_or(10.0);
    let side = |item: &Item| (item.rect.x0, item.rect.x1);
    split(items.to_vec(), side, size * 0.8)
}

/// A strip can cross two columns of cards by chance; they are still columns.
fn is_side_by_side(above: &[Item], below: &[Item]) -> bool {
    let has_card = |items: &[Item]| items.iter().any(|item| item.text().is_none());
    let columns =
        |items: Vec<Item>| join_rows(split(items, |item| (item.rect.x0, item.rect.x1), 1.0)).len();
    has_card(above)
        && has_card(below)
        && columns(above.to_vec()) > 1
        && columns([above, below].concat()) > 1
}

/// Take out the few lines under the first column that come after all of them.
fn below_columns(columns: &mut [Vec<Item>], total: usize) -> Vec<Item> {
    let bottom = columns[1..]
        .iter()
        .flatten()
        .map(|item| item.rect.y1)
        .fold(f64::MIN, f64::max);
    let is_below = |item: &Item| item.rect.y0 > bottom + item.rect.height() * 0.5;
    if columns[0].iter().filter(|item| is_below(item)).count() * 5 > total {
        return Vec::new();
    }
    let (after, rest) = std::mem::take(&mut columns[0])
        .into_iter()
        .partition(is_below);
    columns[0] = rest;
    after
}

fn band_pieces(mut band: Vec<Item>, out: &mut Vec<Piece>) {
    band.sort_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0));
    if band.iter().all(|item| item.text().is_some()) {
        let first = band[0].rect;
        let is_line = band.iter().all(|item| {
            let overlap = item.rect.y1.min(first.y1) - item.rect.y0.max(first.y0);
            overlap > 0.5 * item.rect.height().min(first.height())
        });
        if is_line {
            let segments = band.iter().filter_map(|item| item.text().cloned());
            out.push(Piece::Line(segments.collect()));
            return;
        }
    }
    if band.len() == 1 {
        match band.remove(0).kind {
            Kind::Text(segment) => out.push(Piece::Line(vec![segment])),
            Kind::Piece(piece) => out.push(piece),
        }
        return;
    }
    let letters = |item: &Item| item.text().map_or(1000, |text| text.text().chars().count());
    let is_short = band.iter().map(letters).sum::<usize>() <= 60;
    let mut parts = split(band, |item| (item.rect.x0, item.rect.x1), 1.0);
    if is_short {
        // A label over a value, with a note beside them.
        parts
            .iter_mut()
            .for_each(|part| part.sort_by(|a, b| a.rect.y0.total_cmp(&b.rect.y0)));
        let texts = parts
            .iter()
            .flatten()
            .filter_map(|item| item.text().cloned());
        out.push(Piece::Line(texts.collect()));
        return;
    }
    let mut parts = join_rows(parts);
    if parts.len() == 1 {
        // The rows line up, but something reaches over them.
        parts = split(parts.remove(0), |item| (item.rect.x0, item.rect.x1), 1.0);
    }
    if parts.len() > 1 {
        for part in parts {
            out.extend(order(part));
        }
        return;
    }
    // Things that overlap: read them from top to bottom.
    let mut rest = parts.into_iter().flatten().collect::<Vec<_>>();
    rest.sort_by(|a, b| a.rect.y0.total_cmp(&b.rect.y0));
    for item in rest {
        match item.kind {
            Kind::Text(segment) => out.push(Piece::Line(vec![segment])),
            Kind::Piece(piece) => out.push(piece),
        }
    }
}

/// Join the columns of a grid, whose rows start at the same height, so that it
/// is read row by row.
fn join_rows(parts: Vec<Vec<Item>>) -> Vec<Vec<Item>> {
    let tops = |part: &[Item]| -> Vec<f64> {
        let bands = bands(part.to_vec());
        bands.iter().map(|band| band[0].rect.y0).collect()
    };
    let mut joined: Vec<(Vec<f64>, Vec<Item>)> = Vec::new();
    for part in parts {
        let own = tops(&part);
        if let Some((last, items)) = joined.last_mut() {
            let same = own
                .iter()
                .filter(|top| last.iter().any(|other| (*top - other).abs() < 3.0));
            if same.count() * 5 >= own.len().min(last.len()) * 3 {
                *last = own;
                items.extend(part);
                continue;
            }
        }
        joined.push((own, part));
    }
    joined.into_iter().map(|(_, part)| part).collect()
}

fn bands(items: Vec<Item>) -> Vec<Vec<Item>> {
    split(items, |item| (item.rect.y0, item.rect.y1), 0.0)
}

/// Split where an empty strip wider than `gap` crosses all the items.
fn split(mut items: Vec<Item>, side: impl Fn(&Item) -> (f64, f64), gap: f64) -> Vec<Vec<Item>> {
    items.sort_by(|a, b| side(a).0.total_cmp(&side(b).0));
    let mut parts: Vec<Vec<Item>> = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for item in items {
        let (from, to) = side(&item);
        match parts.last_mut() {
            Some(part) if from <= end + gap => part.push(item),
            _ => parts.push(vec![item]),
        }
        end = end.max(to);
    }
    parts
}

/// Columns of running text, as in a newspaper or beside a menu.
fn prose_columns(items: &[Item]) -> Option<Vec<Vec<Item>>> {
    if items.len() < 5 {
        return None;
    }
    let parts = column_parts(items);
    let rows = |part: &[Item]| bands(part.to_vec()).len();
    let is_prose = |part: &Vec<Item>| {
        let texts: Vec<_> = part.iter().filter_map(Item::text).collect();
        let left = part
            .iter()
            .map(|item| item.rect.x0)
            .fold(f64::MAX, f64::min);
        let right = part
            .iter()
            .map(|item| item.rect.x1)
            .fold(f64::MIN, f64::max);
        let count = texts.len() as f64;
        let width: f64 = texts.iter().map(|text| text.rect.width()).sum();
        let letters: usize = texts.iter().map(|text| text.text().chars().count()).sum();
        texts.len() >= 3 && width / count > 0.55 * (right - left) && letters as f64 / count > 22.0
    };
    let counts: Vec<_> = parts.iter().map(|part| rows(part)).collect();
    let most = counts.iter().max().copied().unwrap_or(0);
    // Few lines beside many are the short cells of a table.
    let is_columns = parts.len() > 1
        && parts.iter().any(is_prose)
        && counts.iter().all(|count| *count >= 2 && count * 3 >= most);
    is_columns.then_some(parts)
}

// ---- Tables with drawn lines ----

struct Grid {
    columns: Vec<f64>,
    rows: Vec<f64>,
    across: Vec<Edge>,
    down: Vec<Edge>,
}

#[derive(Clone, Copy)]
struct Edge {
    at: f64,
    from: f64,
    to: f64,
}

fn grids(shapes: &[Shape]) -> Vec<Grid> {
    let (mut across, mut down) = (Vec::new(), Vec::new());
    for Shape { rect, filled, .. } in shapes {
        let horizontal = |at| Edge {
            at,
            from: rect.x0,
            to: rect.x1,
        };
        let vertical = |at| Edge {
            at,
            from: rect.y0,
            to: rect.y1,
        };
        if rect.height() <= SNAP && rect.width() > 8.0 {
            across.push(horizontal(rect.center().y));
        } else if rect.width() <= SNAP && rect.height() > 5.0 {
            down.push(vertical(rect.center().x));
        } else if !filled && rect.width() > 8.0 && rect.height() > 5.0 {
            across.extend([horizontal(rect.y0), horizontal(rect.y1)]);
            down.extend([vertical(rect.x0), vertical(rect.x1)]);
        }
    }
    if across.len() + down.len() > MAX_EDGES {
        return Vec::new();
    }
    // Lines that cross belong to the same table.
    let total = across.len() + down.len();
    let mut table: Vec<usize> = (0..total).collect();
    fn root(table: &mut [usize], mut index: usize) -> usize {
        while table[index] != index {
            table[index] = table[table[index]];
            index = table[index];
        }
        index
    }
    for (i, h) in across.iter().enumerate() {
        for (j, v) in down.iter().enumerate() {
            let crosses = (h.from - SNAP..=h.to + SNAP).contains(&v.at)
                && (v.from - SNAP..=v.to + SNAP).contains(&h.at);
            if crosses {
                let (a, b) = (root(&mut table, i), root(&mut table, across.len() + j));
                table[a] = b;
            }
        }
    }
    let mut grids = Vec::new();
    for group in 0..total {
        if table[group] != group {
            continue;
        }
        let mut own = |edges: &[Edge], offset: usize| -> Vec<Edge> {
            let edges = edges.iter().enumerate();
            let edges = edges.filter(|(index, _)| root(&mut table, offset + index) == group);
            edges.map(|(_, edge)| *edge).collect()
        };
        let (own_across, own_down) = (own(&across, 0), own(&down, across.len()));
        let grid = Grid {
            rows: distinct(own_across.iter().map(|edge| edge.at).collect()),
            columns: distinct(own_down.iter().map(|edge| edge.at).collect()),
            across: own_across,
            down: own_down,
        };
        if grid.rows.len() >= 3 && grid.columns.len() >= 3 {
            grids.push(grid);
        }
    }
    grids
}

/// Whether a line separates two cells.
fn is_drawn(edges: &[Edge], at: f64, sides: &[f64], cell: usize) -> bool {
    let middle = (sides[cell] + sides[cell + 1]) / 2.0;
    edges
        .iter()
        .any(|edge| (edge.at - at).abs() < SNAP * 1.5 && (edge.from..=edge.to).contains(&middle))
}

fn distinct(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values.dedup_by(|next, last| *next - *last < SNAP);
    values
}

impl Grid {
    fn rect(&self) -> Rect {
        let last = |values: &[f64]| values[values.len() - 1];
        Rect::new(
            self.columns[0],
            self.rows[0],
            last(&self.columns),
            last(&self.rows),
        )
    }

    /// Move the text of the cells out of the page. `None` if this is a drawing
    /// or the frame of something else.
    fn take(&self, page: &mut Page) -> Option<Vec<Vec<Vec<Segment>>>> {
        let (rows, columns) = (self.rows.len() - 1, self.columns.len() - 1);
        let cell = |glyph: &Glyph| {
            let find = |lines: &[f64], at: f64| {
                lines
                    .windows(2)
                    .position(|pair| (pair[0]..pair[1]).contains(&at))
            };
            let mut row = find(&self.rows, glyph.baseline - glyph.size * 0.3)?;
            let mut column = find(&self.columns, (glyph.x0 + glyph.x1) / 2.0)?;
            // A cell over many columns or rows is written in the first one.
            while column > 0 && !is_drawn(&self.down, self.columns[column], &self.rows, row) {
                column -= 1;
            }
            while row > 0 && !is_drawn(&self.across, self.rows[row], &self.columns, column) {
                row -= 1;
            }
            Some(row * columns + column)
        };
        let mut cells: Vec<Vec<Glyph>> = vec![Vec::new(); rows * columns];
        for glyph in &page.glyphs {
            if let Some(index) = cell(glyph) {
                cells[index].push(glyph.clone());
            }
        }
        let filled = cells.iter().filter(|cell| !cell.is_empty()).count();
        let is_page_frame = cells.iter().any(|cell| cell.len() > 800);
        if filled < 3 || filled * 4 < cells.len() || is_page_frame {
            return None;
        }
        page.glyphs.retain(|glyph| cell(glyph).is_none());
        let mut table: Vec<Vec<Vec<Segment>>> = Vec::with_capacity(rows);
        let mut cells = cells.into_iter();
        for _ in 0..rows {
            let row = cells.by_ref().take(columns);
            let row = row.map(|cell| segments(cell, &page.links)).collect();
            table.extend(unmerge(row));
        }
        table.retain(|row| row.iter().any(|cell| !cell.is_empty()));
        for column in (0..columns).rev() {
            if table.iter().all(|row| row[column].is_empty()) {
                table.iter_mut().for_each(|row| {
                    row.remove(column);
                });
            }
        }
        Some(table)
    }
}

/// Visit all the text in reading order.
pub fn for_each_segment<'a>(
    pieces: impl Iterator<Item = &'a Piece>,
    visit: &mut dyn FnMut(&'a Segment),
) {
    for piece in pieces {
        match piece {
            Piece::Line(line) => line.iter().for_each(&mut *visit),
            Piece::Table(rows) => rows.iter().flatten().flatten().for_each(&mut *visit),
            Piece::Group(group) => for_each_segment(group.iter(), visit),
            Piece::Picture(_) => {}
        }
    }
}

/// Rows with no line between them: most cells have the same lines of text.
fn unmerge(row: Vec<Vec<Segment>>) -> Vec<Vec<Vec<Segment>>> {
    let starts = |cell: &Vec<Segment>| {
        let mut lines: Vec<f64> = cell.iter().map(|segment| segment.baseline).collect();
        lines.dedup_by(|a, b| (*a - *b).abs() < 2.0);
        lines
    };
    let lines: Vec<Vec<f64>> = row.iter().map(starts).collect();
    let used: Vec<&Vec<f64>> = lines.iter().filter(|lines| !lines.is_empty()).collect();
    let Some(most) = used.iter().max_by_key(|lines| lines.len()) else {
        return vec![row];
    };
    let near = |a: f64, b: f64| (a - b).abs() < 3.0;
    let same = used.iter().filter(|lines| {
        lines.len() * 3 >= most.len() * 2
            && lines
                .iter()
                .all(|line| most.iter().any(|other| near(*line, *other)))
    });
    if most.len() < 2 || used.len() < 2 || same.count() * 3 < used.len() * 2 {
        return vec![row];
    }
    let mut rows = vec![vec![Vec::new(); row.len()]; most.len()];
    for (column, cell) in row.into_iter().enumerate() {
        for segment in cell {
            let distance = |line: &f64| (line - segment.baseline).abs();
            let line = (0..most.len())
                .min_by(|a, b| distance(&most[*a]).total_cmp(&distance(&most[*b])))
                .unwrap_or(0);
            rows[line][column].push(segment);
        }
    }
    rows
}
