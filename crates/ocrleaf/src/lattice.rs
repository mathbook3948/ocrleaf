use crate::bitmap::BitPage;
use crate::input::Scale;
use crate::recognizer::InkBox;
use crate::shapes::FloatBox;
use crate::trig::Frame;
use crate::work;

/// The most primitives one edge joins.
pub(crate) const MAX_SPAN: usize = 5;
const MIN_INK: u32 = 5;
const SPLIT_PERCENT: i32 = 115;
const MIN_PART_PERCENT: i32 = 20;
const VALLEY_PERCENT: u32 = 60;
const NARROW_SPLIT_PERCENT: i32 = 40;
const NARROW_VALLEY_PERCENT: u32 = 35;
const MAX_WIDTH_PERCENT: i32 = 130;
const MAX_JOIN_GAP_PERCENT: i32 = 35;
const MIN_PARTS_FOR_LATIN: usize = 8;
const BROAD_PART_PERCENT: i32 = 80;
const MAX_BROAD_SHARE: usize = 10;
const LATIN_LIMIT_PERCENT: i32 = 50;
const FORCED_MIN_PART_PERCENT: i32 = 15;
const LABEL_ROWS: usize = 64;
const LABEL_WIDTH: usize = 3 * LABEL_ROWS;
const LABEL_SEGMENTS: usize = (LABEL_WIDTH.div_ceil(2) + 1) * LABEL_ROWS;
const GLYPH_HEIGHT_PERCENT: i32 = 40;
const MAX_KERN_PERCENT: i32 = 25;
const LOW_PERCENT: u32 = 150;
const LOW_STROKE_PERCENT: i32 = 20;

/// One run of columns of the line in the deskewed frame, with the rows its ink spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Primitive {
    pub(crate) x0: i32,
    pub(crate) x1: i32,
    pub(crate) y0: i32,
    pub(crate) y1: i32,
    pub(crate) forced: bool,
}

/// A line cut into primitive segments, left to right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Segmented {
    pub(crate) height: i32,
    pub(crate) primitives: Vec<Primitive>,
}

/// A run of consecutive primitives that may be one character, between two cut positions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) from: u32,
    pub(crate) to: u32,
    pub(crate) x0: i32,
    pub(crate) x1: i32,
    pub(crate) y0: i32,
    pub(crate) y1: i32,
    pub(crate) gap_squared: u64,
}

impl Edge {
    pub(crate) fn width(&self) -> i32 {
        self.x1 - self.x0
    }

    pub(crate) fn region(&self) -> InkBox {
        InkBox {
            x0: self.x0,
            y0: self.y0 - 1,
            x1: self.x1,
            y1: self.y1 + 1,
        }
    }
}

struct Columns {
    first: i32,
    ink: Vec<u32>,
    top: Vec<i32>,
    bottom: Vec<i32>,
}

fn project(bits: &BitPage, frame: Frame, bounds: (i32, i32, i32, i32)) -> Columns {
    let (x0, y0, x1, y1) = bounds;
    let width = (x1 - x0).max(0) as usize;
    let mut columns = Columns {
        first: x0,
        ink: vec![0; width],
        top: vec![i32::MAX; width],
        bottom: vec![i32::MIN; width],
    };
    for fy in y0..y1 {
        work::add(width as u64);
        for column in 0..width {
            let (x, y) = frame.page_pixel(
                i64::from(x0) + column as i64,
                i64::from(fy),
                bits.width,
                bits.height,
            );
            if x >= 0
                && y >= 0
                && (x as usize) < bits.width
                && (y as usize) < bits.height
                && bits.get(x as usize, y as usize)
            {
                columns.ink[column] += 1;
                columns.top[column] = columns.top[column].min(fy);
                columns.bottom[column] = columns.bottom[column].max(fy + 1);
            }
        }
    }
    columns
}

impl Columns {
    fn one_stroke(&self, at: usize) -> bool {
        let span = (self.bottom[at] - self.top[at]).max(0) as u32;
        span <= 2 * self.ink[at]
    }
}

fn stroke_end(columns: &Columns, dip: &Dip, end: usize) -> usize {
    let mut cut = dip.last + 1;
    while cut < end
        && columns.one_stroke(cut)
        && smoothed(&columns.ink, cut) * 100 <= dip.level * LOW_PERCENT
    {
        work::add(1);
        cut += 1;
    }
    cut
}

fn smoothed(ink: &[u32], at: usize) -> u32 {
    let before = if at > 0 { ink[at - 1] } else { 0 };
    let after = ink.get(at + 1).copied().unwrap_or(0);
    before + 2 * ink[at] + after
}

struct Limits {
    wide: usize,
    narrow: usize,
    min_part: usize,
}

struct Dip {
    first: usize,
    last: usize,
    level: u32,
    left: u32,
}

fn split_run(columns: &Columns, from: usize, to: usize, limits: &Limits, out: &mut Vec<Part>) {
    let ink = &columns.ink;
    let mut start = from;
    let mut peak = 0u32;
    let mut right = 0u32;
    let mut dip: Option<Dip> = None;
    for at in from..to {
        work::add(1);
        let width = to - start;
        let depth = if width > limits.wide {
            VALLEY_PERCENT
        } else if width > limits.narrow {
            NARROW_VALLEY_PERCENT
        } else {
            break;
        };
        let level = smoothed(ink, at);
        let eligible = at >= start + limits.min_part && at + limits.min_part < to;
        match dip.as_mut() {
            Some(held) if level == held.level && right == level && eligible => held.last = at,
            Some(held) if level < held.level && eligible => {
                *held = Dip {
                    first: at,
                    last: at,
                    level,
                    left: peak,
                };
                right = level;
            }
            Some(_) => right = right.max(level),
            None if eligible => {
                dip = Some(Dip {
                    first: at,
                    last: at,
                    level,
                    left: peak,
                });
                right = level;
            }
            None => {}
        }
        peak = peak.max(level);
        if let Some(held) = &dip
            && held.level * 100 <= held.left.min(right) * depth
        {
            let cut = if (held.first..=held.last).all(|at| columns.one_stroke(at)) {
                stroke_end(columns, held, to - limits.min_part)
            } else {
                (held.first + held.last) / 2
            };
            out.push((start, cut, false));
            start = cut;
            peak = right;
            right = 0;
            dip = None;
        }
    }
    out.push((start, to, false));
}

/// The most parts a line of `width` columns is cut into, since runs of ink are apart by at least
/// one empty column and every cut leaves at least two columns on each side.
pub(crate) fn max_parts(width: usize) -> usize {
    width.div_ceil(2) + 1
}

/// The bytes [`segment`] allocates for a line of `width` columns besides the projection: the
/// runs, the parts after the forced cuts, and the primitives, each allocated once at their most.
pub(crate) fn segment_bytes(width: usize) -> usize {
    max_parts(width)
        .saturating_mul(2 * size_of::<Part>() + size_of::<Primitive>())
        .saturating_add(Labeler::BYTES)
}

struct Labeler {
    parent: Vec<u32>,
    boxes: Vec<[i32; 4]>,
    previous: Vec<(i32, i32, u32)>,
    current: Vec<(i32, i32, u32)>,
    tall: Vec<(i32, i32)>,
    cuts: Vec<usize>,
}

impl Labeler {
    const BYTES: usize = LABEL_SEGMENTS
        * (size_of::<u32>() + size_of::<[i32; 4]>() + size_of::<(i32, i32)>() + size_of::<usize>())
        + 2 * (LABEL_WIDTH.div_ceil(2) + 1) * size_of::<(i32, i32, u32)>();

    fn new() -> Self {
        let row = LABEL_WIDTH.div_ceil(2) + 1;
        Self {
            parent: Vec::with_capacity(LABEL_SEGMENTS),
            boxes: Vec::with_capacity(LABEL_SEGMENTS),
            previous: Vec::with_capacity(row),
            current: Vec::with_capacity(row),
            tall: Vec::with_capacity(LABEL_SEGMENTS),
            cuts: Vec::with_capacity(LABEL_SEGMENTS),
        }
    }

    fn root(&mut self, mut at: u32) -> u32 {
        while self.parent[at as usize] != at {
            let up = self.parent[self.parent[at as usize] as usize];
            self.parent[at as usize] = up;
            at = up;
        }
        at
    }

    fn stands_apart(&self, glyphs: usize, x0: i32, x1: i32) -> bool {
        work::add(glyphs as u64);
        self.tall[..glyphs].iter().all(|&(from, to)| {
            let overlap = x1.min(to) - x0.max(from);
            overlap * 100 <= (x1 - x0).min(to - from) * MAX_KERN_PERCENT
        })
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.root(a), self.root(b));
        if a != b {
            self.parent[a.max(b) as usize] = a.min(b);
        }
    }
}

fn kerned_cuts(
    bits: &BitPage,
    frame: Frame,
    bounds: (i32, i32, i32, i32),
    run: (usize, usize),
    height: i32,
    labeler: &mut Labeler,
) {
    labeler.cuts.clear();
    let (from, to) = run;
    let rows = (bounds.3 - bounds.1).max(1) as usize;
    let step = rows.div_ceil(LABEL_ROWS);
    let grid_rows = rows.div_ceil(step);
    let grid_width = (to - from).div_ceil(step);
    if grid_width > LABEL_WIDTH {
        return;
    }
    labeler.parent.clear();
    labeler.boxes.clear();
    labeler.previous.clear();
    for gy in 0..grid_rows {
        work::add((grid_width * step * step) as u64);
        labeler.current.clear();
        let mut open: Option<i32> = None;
        for gx in 0..=grid_width {
            let inked = gx < grid_width
                && (0..step * step).any(|cell| {
                    let x = bounds.0 + (from + gx * step + cell % step) as i32;
                    let y = bounds.1 + (gy * step + cell / step) as i32;
                    x < bounds.0 + to as i32 && y < bounds.3 && inked(bits, frame, x, y)
                });
            match (inked, open) {
                (true, None) => open = Some(gx as i32),
                (false, Some(start)) => {
                    let id = labeler.parent.len() as u32;
                    labeler.parent.push(id);
                    labeler
                        .boxes
                        .push([start, gx as i32, gy as i32, gy as i32 + 1]);
                    labeler.current.push((start, gx as i32, id));
                    open = None;
                }
                _ => {}
            }
        }
        let mut above = 0;
        for index in 0..labeler.current.len() {
            let (x0, x1, id) = labeler.current[index];
            while above < labeler.previous.len() && labeler.previous[above].1 < x0 {
                above += 1;
            }
            let mut next = above;
            while next < labeler.previous.len() && labeler.previous[next].0 <= x1 {
                let other = labeler.previous[next].2;
                labeler.join(id, other);
                next += 1;
            }
        }
        std::mem::swap(&mut labeler.previous, &mut labeler.current);
    }
    for id in 0..labeler.parent.len() as u32 {
        let root = labeler.root(id) as usize;
        let [x0, x1, y0, y1] = labeler.boxes[id as usize];
        let held = &mut labeler.boxes[root];
        *held = [
            held[0].min(x0),
            held[1].max(x1),
            held[2].min(y0),
            held[3].max(y1),
        ];
    }
    labeler.tall.clear();
    let step = step as i32;
    let min_width = (height * MIN_PART_PERCENT / 100).max(2);
    for id in 0..labeler.parent.len() {
        let [x0, x1, y0, y1] = labeler.boxes[id];
        if labeler.parent[id] == id as u32
            && (y1 - y0) * step * 100 >= height * GLYPH_HEIGHT_PERCENT
            && (x1 - x0) * step >= min_width
        {
            labeler.tall.push((x0, x1));
        }
    }
    let glyphs = labeler.tall.len();
    for id in 0..labeler.parent.len() {
        let [x0, x1, y0, y1] = labeler.boxes[id];
        let low_stroke = labeler.parent[id] == id as u32
            && (y1 - y0) * step * 100 <= height * LOW_STROKE_PERCENT
            && y0 * step * 2 >= height
            && (x1 - x0) * step >= min_width;
        if low_stroke && labeler.stands_apart(glyphs, x0, x1) {
            labeler.tall.push((x0, x1));
        }
    }
    labeler.tall.sort_unstable();
    let mut reach: Option<(i32, i32)> = None;
    for &(x0, x1) in &labeler.tall {
        let Some((end, width)) = reach else {
            reach = Some((x1, x1 - x0));
            continue;
        };
        if x1 <= end {
            continue;
        }
        let overlap = end - x0;
        if overlap * 100 <= width.min(x1 - x0) * MAX_KERN_PERCENT {
            labeler.cuts.push(from + ((x0 + end) * step / 2) as usize);
        }
        reach = Some((x1, x1 - x0));
    }
}

fn inked(bits: &BitPage, frame: Frame, fx: i32, fy: i32) -> bool {
    let (x, y) = frame.page_pixel(i64::from(fx), i64::from(fy), bits.width, bits.height);
    x >= 0
        && y >= 0
        && (x as usize) < bits.width
        && (y as usize) < bits.height
        && bits.get(x as usize, y as usize)
}

fn split_part(parts: &mut Vec<Part>, first: usize, cut: usize, min_part: usize) {
    let Some(index) = parts[first..]
        .iter()
        .position(|&(start, end, _)| start < cut && cut < end)
        .map(|index| first + index)
    else {
        return;
    };
    let (start, end, forced) = parts[index];
    if cut - start < min_part || end - cut < min_part {
        return;
    }
    parts[index] = (start, cut, forced);
    parts.push((cut, end, true));
}

type Part = (usize, usize, bool);

fn force_split(ink: &[u32], part: Part, limit: usize, floor: usize, out: &mut Vec<Part>) {
    let (from, to, forced) = part;
    if to - from <= limit || to - from < 2 * floor + 1 {
        out.push(part);
        return;
    }
    work::add((to - from) as u64);
    let middle = (from + to) / 2;
    let cut = (from + floor..=to - floor)
        .min_by_key(|&at| (smoothed(ink, at.min(ink.len() - 1)), at.abs_diff(middle)))
        .unwrap_or(middle);
    force_split(ink, (from, cut, forced), limit, floor, out);
    force_split(ink, (cut, to, true), limit, floor, out);
}

/// Cuts a line into primitive segments in its deskewed frame. Columns that hold ink form runs,
/// which joins every part that overlaps another horizontally, such as the pieces of a Hangul
/// syllable and the dot of an i, and a run wider than a character is cut again at the valleys of
/// its vertical projection, where two characters touch.
pub(crate) fn segment(bits: &BitPage, frame: Frame, line: &FloatBox, scale: Scale) -> Segmented {
    let bounds = (
        line.x0.floor() as i32 - 1,
        line.y0.floor() as i32 - 1,
        line.x1.ceil() as i32 + 1,
        line.y1.ceil() as i32 + 1,
    );
    let height = ((line.y1 - line.y0).round() as i32).max(1);
    let columns = project(bits, frame, bounds);
    let min_ink = (MIN_INK * scale.dpi * scale.dpi / 90_000).max(2);
    let limits = Limits {
        wide: (height * SPLIT_PERCENT / 100).max(2) as usize,
        narrow: (height * NARROW_SPLIT_PERCENT / 100).max(2) as usize,
        min_part: (height * MIN_PART_PERCENT / 100).max(2) as usize,
    };
    let width = columns.ink.len();
    let mut parts: Vec<Part> = Vec::with_capacity(max_parts(width));
    let mut labeler: Option<Labeler> = None;
    let mut at = 0;
    while at < width {
        if columns.ink[at] == 0 {
            at += 1;
            continue;
        }
        let start = at;
        let mut total = 0u32;
        while at < width && columns.ink[at] > 0 {
            total += columns.ink[at];
            at += 1;
        }
        work::add((at - start) as u64);
        if total >= min_ink {
            let first = parts.len();
            split_run(&columns, start, at, &limits, &mut parts);
            if at - start > limits.narrow {
                let labeler = labeler.get_or_insert_with(Labeler::new);
                kerned_cuts(bits, frame, bounds, (start, at), height, labeler);
                for &cut in &labeler.cuts {
                    split_part(&mut parts, first, cut, limits.min_part);
                }
            }
        }
    }
    parts.sort_unstable();
    let mut limit = (height * MAX_WIDTH_PERCENT / 100).max(2) as usize;
    if parts.len() >= MIN_PARTS_FOR_LATIN {
        let broad = (height * BROAD_PART_PERCENT / 100).max(2) as usize;
        let broad_parts = parts
            .iter()
            .filter(|&&(start, end, _)| end - start > broad)
            .count();
        if broad_parts * 100 < parts.len() * MAX_BROAD_SHARE {
            limit = limit.min((height * LATIN_LIMIT_PERCENT / 100).max(2) as usize);
        }
    }
    let floor = (height * FORCED_MIN_PART_PERCENT / 100).max(2) as usize;
    let mut cut: Vec<Part> = Vec::with_capacity(max_parts(width));
    for part in parts {
        force_split(&columns.ink, part, limit.max(2 * floor), floor, &mut cut);
    }
    let parts = cut;
    let mut primitives = Vec::with_capacity(max_parts(width));
    for (start, end, forced) in parts {
        let mut inked = (start..end).filter(|&column| columns.ink[column] > 0);
        let Some(first) = inked.next() else {
            continue;
        };
        let last = inked.next_back().unwrap_or(first);
        let top = (first..=last).map(|c| columns.top[c]).min().unwrap_or(0);
        let bottom = (first..=last).map(|c| columns.bottom[c]).max().unwrap_or(0);
        primitives.push(Primitive {
            x0: columns.first + first as i32,
            x1: columns.first + last as i32 + 1,
            y0: top,
            y1: bottom,
            forced,
        });
    }
    Segmented { height, primitives }
}

/// The edge that holds the primitive at `index` alone.
pub(crate) fn primitive_edge(index: usize, primitive: &Primitive) -> Edge {
    Edge {
        from: index as u32,
        to: index as u32 + 1,
        x0: primitive.x0,
        x1: primitive.x1,
        y0: primitive.y0,
        y1: primitive.y1,
        gap_squared: 0,
    }
}

fn natural_count(segmented: &Segmented) -> usize {
    segmented
        .primitives
        .iter()
        .enumerate()
        .filter(|(index, primitive)| *index == 0 || !primitive.forced)
        .count()
}

/// One edge for each piece of the line that no cut was forced inside, which reads a line without
/// joining pieces, so that a piece that only a forced cut made is never read alone.
pub(crate) fn natural_edges(segmented: &Segmented) -> Vec<Edge> {
    let mut found: Vec<Edge> = Vec::with_capacity(natural_count(segmented));
    for (index, primitive) in segmented.primitives.iter().enumerate() {
        match found.last_mut() {
            Some(last) if primitive.forced => {
                last.to = index as u32 + 1;
                last.x1 = last.x1.max(primitive.x1);
                last.y0 = last.y0.min(primitive.y0);
                last.y1 = last.y1.max(primitive.y1);
            }
            _ => found.push(primitive_edge(index, primitive)),
        }
    }
    found
}

fn walk_edges(segmented: &Segmented, counted: bool, visit: &mut impl FnMut(Edge)) {
    let primitives = &segmented.primitives;
    let height = segmented.height;
    let widest = height * MAX_WIDTH_PERCENT / 100;
    let widest_gap = height * MAX_JOIN_GAP_PERCENT / 100;
    for (from, first) in primitives.iter().enumerate() {
        let mut edge = primitive_edge(from, first);
        visit(edge);
        for (offset, next) in primitives[from + 1..].iter().take(MAX_SPAN - 1).enumerate() {
            if counted {
                work::add(1);
            }
            let gap = next.x0 - edge.x1;
            if gap > widest_gap || next.x1 - edge.x0 > widest {
                break;
            }
            edge = Edge {
                from: from as u32,
                to: (from + offset + 2) as u32,
                x0: edge.x0,
                x1: next.x1,
                y0: edge.y0.min(next.y0),
                y1: edge.y1.max(next.y1),
                gap_squared: edge.gap_squared + (gap.max(0) as u64) * (gap.max(0) as u64),
            };
            visit(edge);
        }
    }
}

/// How many edges [`edges`] returns for the same arguments, found without allocating them.
pub(crate) fn count_edges(segmented: &Segmented, allow_joins: bool) -> usize {
    if !allow_joins {
        return natural_count(segmented);
    }
    let mut count = 0;
    walk_edges(segmented, false, &mut |_| count += 1);
    count
}

/// Every edge of the lattice: for each cut position, the runs of one to `MAX_SPAN` primitives
/// that are not wider than a character and do not hold a gap wider than a stroke gap. The vector
/// is allocated once, at the size [`count_edges`] gives.
pub(crate) fn edges(segmented: &Segmented, allow_joins: bool) -> Vec<Edge> {
    if !allow_joins {
        return natural_edges(segmented);
    }
    let mut found = Vec::with_capacity(count_edges(segmented, true));
    walk_edges(segmented, true, &mut |edge| found.push(edge));
    found
}

#[cfg(test)]
#[path = "lattice.test.rs"]
mod tests;
