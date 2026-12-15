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

/// One run of columns of the line in the deskewed frame, with the rows its ink spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Primitive {
    pub(crate) x0: i32,
    pub(crate) x1: i32,
    pub(crate) y0: i32,
    pub(crate) y1: i32,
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

fn split_run(ink: &[u32], from: usize, to: usize, limits: &Limits, out: &mut Vec<(usize, usize)>) {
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
            let cut = (held.first + held.last) / 2;
            out.push((start, cut));
            start = cut;
            peak = right;
            right = 0;
            dip = None;
        }
    }
    out.push((start, to));
}

/// The most parts a line of `width` columns is cut into, since runs of ink are apart by at least
/// one empty column and every cut leaves at least two columns on each side.
pub(crate) fn max_parts(width: usize) -> usize {
    width.div_ceil(2) + 1
}

/// The bytes [`segment`] allocates for a line of `width` columns besides the projection: the
/// parts and the primitives, each allocated once at their most.
pub(crate) fn segment_bytes(width: usize) -> usize {
    max_parts(width).saturating_mul(size_of::<(usize, usize)>() + size_of::<Primitive>())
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
    let mut parts: Vec<(usize, usize)> = Vec::with_capacity(max_parts(width));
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
            split_run(&columns.ink, start, at, &limits, &mut parts);
        }
    }
    parts.sort_unstable();
    let mut primitives = Vec::with_capacity(max_parts(width));
    for (start, end) in parts {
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

fn walk_edges(
    segmented: &Segmented,
    (allow_joins, counted): (bool, bool),
    visit: &mut impl FnMut(Edge),
) {
    let primitives = &segmented.primitives;
    let height = segmented.height;
    let widest = height * MAX_WIDTH_PERCENT / 100;
    let widest_gap = height * MAX_JOIN_GAP_PERCENT / 100;
    for (from, first) in primitives.iter().enumerate() {
        let mut edge = primitive_edge(from, first);
        visit(edge);
        if !allow_joins {
            continue;
        }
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
    let mut count = 0;
    walk_edges(segmented, (allow_joins, false), &mut |_| count += 1);
    count
}

/// Every edge of the lattice: for each cut position, the runs of one to `MAX_SPAN` primitives
/// that are not wider than a character and do not hold a gap wider than a stroke gap. The vector
/// is allocated once, at the size [`count_edges`] gives.
pub(crate) fn edges(segmented: &Segmented, allow_joins: bool) -> Vec<Edge> {
    let mut found = Vec::with_capacity(count_edges(segmented, allow_joins));
    walk_edges(segmented, (allow_joins, true), &mut |edge| found.push(edge));
    found
}

#[cfg(test)]
#[path = "lattice.test.rs"]
mod tests;
