use crate::bitmap::BitPage;
use crate::components::Component;
use crate::input::Scale;
use crate::trig::Frame;
use crate::work;

/// The components of a page sorted by what they can be.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Split {
    /// Components of the size of glyphs, which the later stages read as text.
    pub(crate) text: Vec<Component>,
    /// Long thin or sparse components, such as underlines, table borders, and whole table grids.
    pub(crate) line_art: Vec<Component>,
    /// Long thin wires, such as roads and contour lines, which no later stage reads but which tell
    /// that the ink around them is a drawing.
    pub(crate) drawing: Vec<Component>,
}

/// One straight rule in the deskewed frame, in normalized pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rule {
    /// True for a rule along the text direction, false for one across it.
    pub(crate) horizontal: bool,
    /// The coordinate across the rule: `y` for a horizontal rule, `x` for a vertical one.
    pub(crate) position: i32,
    /// The first coordinate along the rule.
    pub(crate) start: i32,
    /// The last coordinate along the rule.
    pub(crate) end: i32,
    /// Which piece of line art the rule was found in, such as one whole table grid.
    pub(crate) art: u32,
}

const MIN_PIXELS_AT_TARGET_SQUARED: u64 = 4;
const THIN_LENGTH: u32 = 100;
const THIN_ASPECT: u32 = 14;
const SPARSE_LENGTH: u32 = 150;
const SPARSE_PERCENT: u64 = 20;
const HUGE_SIDE: u32 = 450;
const WIRY_LENGTH_PER_STROKE: u64 = 18;
const WIRY_PERIMETER_PERCENT: u64 = 180;
const RULE_LENGTH: u32 = 60;

/// The fewest ink pixels a component needs to be more than a speck of dust.
pub(crate) fn speck_pixels(scale: Scale) -> u32 {
    (MIN_PIXELS_AT_TARGET_SQUARED * u64::from(scale.dpi) * u64::from(scale.dpi) / 90_000).max(3)
        as u32
}

/// Sorts components into text candidates and line art. Specks smaller than a period and blobs
/// larger than a glyph can be are dropped. A component is line art when it is long and thin, like
/// an underline or one border, or long and mostly empty, like a whole table grid whose cells hold
/// their text in components of their own.
pub(crate) fn split(components: &[Component], scale: Scale) -> Split {
    let min_pixels = u64::from(speck_pixels(scale));
    let thin_length = scale.pixels(THIN_LENGTH);
    let sparse_length = scale.pixels(SPARSE_LENGTH);
    let huge = scale.pixels(HUGE_SIDE);
    let mut result = Split::default();
    for component in components {
        work::add(1);
        let (width, height) = (component.width(), component.height());
        let (long, short) = (width.max(height), width.min(height).max(1));
        let box_area = u64::from(width) * u64::from(height);
        if u64::from(component.pixels) < min_pixels || component.is_dust() {
            continue;
        }
        let thin = long >= thin_length && long >= THIN_ASPECT * short;
        let sparse =
            long >= sparse_length && u64::from(component.pixels) * 100 < SPARSE_PERCENT * box_area;
        let wiry = long >= thin_length
            && u64::from(long) * u64::from(component.edges)
                >= 2 * WIRY_LENGTH_PER_STROKE * u64::from(component.pixels)
            && 100 * u64::from(component.edges)
                <= WIRY_PERIMETER_PERCENT * 2 * u64::from(width + height);
        if wiry && !thin && !sparse {
            result.drawing.push(*component);
            continue;
        }
        if thin || sparse {
            result.line_art.push(*component);
        } else if width < huge || height < huge {
            result.text.push(*component);
        }
    }
    result
}

fn groups(counts: &[u32], threshold: u32) -> Vec<i64> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < counts.len() {
        if counts[index] < threshold {
            index += 1;
            continue;
        }
        let (mut weight, mut moment) = (0u64, 0u64);
        while index < counts.len() && counts[index] >= threshold {
            weight += u64::from(counts[index]);
            moment += u64::from(counts[index]) * index as u64;
            index += 1;
        }
        found.push(((moment + weight / 2) / weight) as i64);
    }
    found
}

fn ink_at(bits: &BitPage, x: i64, y: i64) -> bool {
    x >= 0
        && y >= 0
        && (x as usize) < bits.width
        && (y as usize) < bits.height
        && bits.get(x as usize, y as usize)
}

const GAP_TOLERANCE: i64 = 2;

#[derive(Debug, Default)]
struct Runs {
    found: Vec<(i64, i64)>,
    ink_since: i64,
}

impl Runs {
    fn close(&mut self, (start, end, ink): (i64, i64, i64), min_length: i64) {
        if end - start < min_length - 1 {
            self.ink_since += ink;
            return;
        }
        match self.found.last_mut() {
            Some((_, last)) if !is_parted(start - *last - 1, self.ink_since, min_length) => {
                *last = end;
            }
            _ => self.found.push((start, end)),
        }
        self.ink_since = 0;
    }
}

fn is_parted(gap: i64, ink: i64, min_length: i64) -> bool {
    gap >= min_length && 2 * ink <= gap
}

fn trace(
    bits: &BitPage,
    frame_cos_sin: (i64, i64),
    horizontal: bool,
    position: i64,
    span: (i64, i64),
    min_length: i64,
) -> Vec<(i32, i32)> {
    let (cos, sin) = frame_cos_sin;
    let mut runs = Runs::default();
    let mut open: Option<(i64, i64, i64)> = None;
    for step in span.0..=span.1 {
        work::add(1);
        let (along, across) = if horizontal {
            (step, position)
        } else {
            (position, step)
        };
        let x = (along * cos - across * sin + 32_768) >> 16;
        let y = (along * sin + across * cos + 32_768) >> 16;
        if ink_at(bits, x, y) {
            let (start, _, ink) = open.unwrap_or((step, step, 0));
            open = Some((start, step, ink + 1));
        } else if let Some(run) = open.filter(|&(_, last, _)| step - last > GAP_TOLERANCE) {
            runs.close(run, min_length);
            open = None;
        }
    }
    if let Some(run) = open {
        runs.close(run, min_length);
    }
    runs.found
        .into_iter()
        .map(|(start, end)| (start as i32, end as i32))
        .collect()
}

const CELL_AT_TARGET: u32 = 256;

struct Grid {
    cell: u32,
    columns: u32,
    rows: u32,
    starts: Vec<u32>,
    members: Vec<u32>,
}

impl Grid {
    fn new(components: &[Component], scale: Scale) -> Self {
        let cell = scale.pixels(CELL_AT_TARGET);
        let columns = scale.width as u32 / cell + 1;
        let rows = scale.height as u32 / cell + 1;
        let mut starts = vec![0u32; (columns * rows) as usize + 1];
        let span = |c: &Component| {
            (
                c.x0 / cell,
                (c.x1 - 1) / cell,
                c.y0 / cell,
                (c.y1 - 1) / cell,
            )
        };
        for component in components {
            let (x0, x1, y0, y1) = span(component);
            for row in y0..=y1 {
                for column in x0..=x1 {
                    starts[(row * columns + column) as usize + 1] += 1;
                }
            }
        }
        for index in 1..starts.len() {
            starts[index] += starts[index - 1];
        }
        let mut fill = starts.clone();
        let mut members = vec![0u32; starts[starts.len() - 1] as usize];
        for (id, component) in components.iter().enumerate() {
            let (x0, x1, y0, y1) = span(component);
            work::add(1);
            for row in y0..=y1 {
                for column in x0..=x1 {
                    let slot = &mut fill[(row * columns + column) as usize];
                    members[*slot as usize] = id as u32;
                    *slot += 1;
                }
            }
        }
        Self {
            cell,
            columns,
            rows,
            starts,
            members,
        }
    }

    fn inside<'a>(
        &'a self,
        components: &'a [Component],
        outer: &'a Component,
    ) -> impl Iterator<Item = &'a Component> + 'a {
        let cell = self.cell;
        let (x0, x1) = (
            outer.x0 / cell,
            ((outer.x1 - 1) / cell).min(self.columns - 1),
        );
        let (y0, y1) = (outer.y0 / cell, ((outer.y1 - 1) / cell).min(self.rows - 1));
        (y0..=y1)
            .flat_map(move |row| (x0..=x1).map(move |column| (row, column)))
            .flat_map(move |(row, column)| {
                let at = (row * self.columns + column) as usize;
                self.members[self.starts[at] as usize..self.starts[at + 1] as usize]
                    .iter()
                    .map(move |&id| (row, column, &components[id as usize]))
            })
            .filter(move |&(row, column, member)| {
                work::add(1);
                row == (member.y0 / cell).max(y0)
                    && column == (member.x0 / cell).max(x0)
                    && member.x0 >= outer.x0
                    && member.x1 <= outer.x1
                    && member.y0 >= outer.y0
                    && member.y1 <= outer.y1
            })
            .map(|(_, _, member)| member)
    }
}

struct Histograms {
    columns: Vec<u32>,
    rows: Vec<u32>,
    x_min: i32,
    y_min: i32,
}

impl Histograms {
    fn add(&mut self, along: i32, across: i32) {
        let column = (along - self.x_min).clamp(0, self.columns.len() as i32 - 1) as usize;
        self.columns[column] += 1;
        let row = (across - self.y_min).clamp(0, self.rows.len() as i32 - 1) as usize;
        self.rows[row] += 1;
    }

    fn remove(&mut self, along: i32, across: i32) {
        let column = (along - self.x_min).clamp(0, self.columns.len() as i32 - 1) as usize;
        self.columns[column] = self.columns[column].saturating_sub(1);
        let row = (across - self.y_min).clamp(0, self.rows.len() as i32 - 1) as usize;
        self.rows[row] = self.rows[row].saturating_sub(1);
    }
}

fn visit_ink(bits: &BitPage, area: &Component, sin: i64, cos: i64, mut sink: impl FnMut(i32, i32)) {
    let first_word = area.x0 as usize / 64;
    let last_word = (area.x1 as usize - 1) / 64;
    for y in area.y0..area.y1 {
        work::add((last_word - first_word + 1) as u64);
        let row = bits.row(y as usize);
        for (index, &word) in row.iter().enumerate().take(last_word + 1).skip(first_word) {
            let mut rest = word;
            while rest != 0 {
                let x = index * 64 + rest.trailing_zeros() as usize;
                rest &= rest - 1;
                if x < area.x0 as usize || x >= area.x1 as usize {
                    continue;
                }
                work::add(1);
                let along = ((x as i64 * cos + i64::from(y) * sin + 32_768) >> 16) as i32;
                let across = ((i64::from(y) * cos - x as i64 * sin + 32_768) >> 16) as i32;
                sink(along, across);
            }
        }
    }
}

/// Finds the rules inside the line art components in the deskewed frame, by counting each
/// component's ink pixels along the frame's rows and columns, without the ink of the text
/// components inside it, which a table grid holds in its cells. A row or column that holds at
/// least a rule length of ink is a rule, and neighbouring ones are one thick rule.
pub(crate) fn find_rules(
    bits: &BitPage,
    text: &[Component],
    line_art: &[Component],
    frame: Frame,
    scale: Scale,
) -> Vec<Rule> {
    let (sin, cos) = (i64::from(frame.sin_q16()), i64::from(frame.cos_q16()));
    let threshold = scale.pixels(RULE_LENGTH);
    let grid = Grid::new(text, scale);
    let mut rules = Vec::new();
    for (art, component) in line_art.iter().enumerate() {
        let art = art as u32;
        let corners = [
            (component.x0, component.y0),
            (component.x1, component.y0),
            (component.x1, component.y1),
            (component.x0, component.y1),
        ]
        .map(|(x, y)| {
            (
                (i64::from(x) * cos + i64::from(y) * sin) >> 16,
                (i64::from(y) * cos - i64::from(x) * sin) >> 16,
            )
        });
        let x_min = corners.iter().map(|c| c.0).min().unwrap_or(0) as i32 - 1;
        let x_max = corners.iter().map(|c| c.0).max().unwrap_or(0) as i32 + 1;
        let y_min = corners.iter().map(|c| c.1).min().unwrap_or(0) as i32 - 1;
        let y_max = corners.iter().map(|c| c.1).max().unwrap_or(0) as i32 + 1;
        let mut histograms = Histograms {
            columns: vec![0; (x_max - x_min + 1) as usize],
            rows: vec![0; (y_max - y_min + 1) as usize],
            x_min,
            y_min,
        };
        visit_ink(bits, component, sin, cos, |along, across| {
            histograms.add(along, across)
        });
        for member in grid.inside(text, component) {
            visit_ink(bits, member, sin, cos, |along, across| {
                histograms.remove(along, across)
            });
        }
        let along_span = (i64::from(x_min), i64::from(x_max));
        let across_span = (i64::from(y_min), i64::from(y_max));
        for index in groups(&histograms.rows, threshold) {
            let position = i64::from(y_min) + index;
            for (start, end) in trace(
                bits,
                (cos, sin),
                true,
                position,
                along_span,
                i64::from(threshold),
            ) {
                rules.push(Rule {
                    horizontal: true,
                    position: position as i32,
                    start,
                    end,
                    art,
                });
            }
        }
        for index in groups(&histograms.columns, threshold) {
            let position = i64::from(x_min) + index;
            for (start, end) in trace(
                bits,
                (cos, sin),
                false,
                position,
                across_span,
                i64::from(threshold),
            ) {
                rules.push(Rule {
                    horizontal: false,
                    position: position as i32,
                    start,
                    end,
                    art,
                });
            }
        }
    }
    rules
}

#[cfg(test)]
#[path = "rules.test.rs"]
mod tests;
