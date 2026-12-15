use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::bitmap::BitPage;
use crate::work;

/// The most components that one page hands on, the largest ones when it holds more.
pub(crate) const MAX_COMPONENTS: usize = 100_000;

/// One 8-connected group of ink pixels, kept as its box and pixel count only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Component {
    pub(crate) x0: u32,
    pub(crate) y0: u32,
    pub(crate) x1: u32,
    pub(crate) y1: u32,
    pub(crate) pixels: u32,
    /// The pixel sides that face a pixel without ink, which is the perimeter of the shape and of
    /// each hole in it.
    pub(crate) edges: u32,
}

/// What the shape of one component says about whether it is part of a letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    /// A shape with a hole or a dent that a straight line across it would cross twice, which a
    /// letter has and a plain stroke or blob does not.
    Letter,
    /// A plain stroke, as thin for its length as a stroke of a letter is, such as an l, a
    /// dash, a slash, or a cross.
    Bar,
    /// A solid dot or blob that no stroke of a letter is as thick as, or a long thin wire that
    /// bends, such as a contour line.
    Mark,
}

const PLAIN_PERIMETER_PERCENT: u64 = 115;
const SOLID_PERIMETER_PERCENT: u64 = 130;
const DUST_STROKE_PERCENT: u64 = 80;
const SOLID_STROKE_PERCENT: u64 = 20;
const COMPACT_ASPECT_PERCENT: u64 = 150;
const WIRE_STROKE_PERCENT: u64 = 8;
const WIRE_ASPECT: u64 = 22;

impl Component {
    /// Whether the component is thinner than any stroke that was printed, which happens when
    /// pixels that touch only at their corners are joined, as in a halftone or a speckled
    /// background, and a stroke of a letter is never that thin.
    pub(crate) fn is_dust(&self) -> bool {
        u64::from(self.pixels) * 200 < DUST_STROKE_PERCENT * u64::from(self.edges)
    }

    /// Judges the shape of the component from its box, its pixel count, and its perimeter, which
    /// are ratios and so give the same answer at any resolution.
    pub(crate) fn ink(&self) -> Ink {
        let (width, height) = (u64::from(self.width()), u64::from(self.height()));
        let edges = u64::from(self.edges).max(1);
        let long = width.max(height).max(1);
        let stroke_percent = 200 * u64::from(self.pixels) / edges * 100 / (100 * long);
        let allowed = if stroke_percent >= SOLID_STROKE_PERCENT {
            SOLID_PERIMETER_PERCENT
        } else {
            PLAIN_PERIMETER_PERCENT
        };
        let plain = 100 * edges <= allowed * 2 * (width + height);
        if !plain {
            let wire = stroke_percent < WIRE_STROKE_PERCENT
                && long >= WIRE_ASPECT * width.min(height).max(1) / 10;
            return if wire { Ink::Mark } else { Ink::Letter };
        }
        let compact = 100 * long <= COMPACT_ASPECT_PERCENT * width.min(height).max(1);
        if stroke_percent >= SOLID_STROKE_PERCENT && compact {
            Ink::Mark
        } else {
            Ink::Bar
        }
    }

    pub(crate) fn width(&self) -> u32 {
        self.x1 - self.x0
    }

    pub(crate) fn height(&self) -> u32 {
        self.y1 - self.y0
    }
}

#[derive(Clone, Copy, Debug)]
struct Run {
    x0: u32,
    x1: u32,
    label: u32,
    below: u32,
}

fn next_set(words: &[u64], from: usize) -> Option<usize> {
    let mut index = from / 64;
    let mut word = *words.get(index)? & (!0u64 << (from % 64));
    while word == 0 {
        index += 1;
        word = *words.get(index)?;
    }
    Some(index * 64 + word.trailing_zeros() as usize)
}

fn next_clear(words: &[u64], from: usize, width: usize) -> usize {
    let mut index = from / 64;
    let mut word = !words[index] & (!0u64 << (from % 64));
    while word == 0 {
        index += 1;
        match words.get(index) {
            Some(&next) => word = !next,
            None => return width,
        }
    }
    (index * 64 + word.trailing_zeros() as usize).min(width)
}

fn runs_of_row(words: &[u64], width: usize, out: &mut Vec<Run>) {
    out.clear();
    let mut x = 0;
    while x < width {
        let Some(start) = next_set(words, x) else {
            break;
        };
        let end = next_clear(words, start, width);
        out.push(Run {
            x0: start as u32,
            x1: end as u32,
            label: 0,
            below: 0,
        });
        x = end;
    }
}

fn find(parent: &mut [u32], mut label: u32) -> u32 {
    while parent[label as usize] != label {
        let grandparent = parent[parent[label as usize] as usize];
        parent[label as usize] = grandparent;
        label = grandparent;
    }
    label
}

type Rank = Reverse<(u32, u32, u32, u32, u32, u32)>;

struct Sweep {
    parent: Vec<u32>,
    stats: Vec<Component>,
    stamp: Vec<u32>,
    free: Vec<u32>,
    live: Vec<u32>,
    next: Vec<u32>,
    kept: BinaryHeap<Rank>,
    min_pixels: u32,
    keep: usize,
}

impl Sweep {
    fn open(&mut self, run: &Run, y: u32) -> u32 {
        let fresh = Component {
            x0: run.x0,
            y0: y,
            x1: run.x1,
            y1: y + 1,
            pixels: 0,
            edges: 0,
        };
        match self.free.pop() {
            Some(slot) => {
                self.parent[slot as usize] = slot;
                self.stats[slot as usize] = fresh;
                self.stamp[slot as usize] = 0;
                slot
            }
            None => {
                let slot = self.parent.len() as u32;
                self.parent.push(slot);
                self.stats.push(fresh);
                self.stamp.push(0);
                slot
            }
        }
    }

    fn join(&mut self, first: u32, second: u32) -> u32 {
        let (low, high) = (first.min(second), first.max(second));
        self.parent[high as usize] = low;
        let absorbed = self.stats[high as usize];
        let target = &mut self.stats[low as usize];
        target.x0 = target.x0.min(absorbed.x0);
        target.y0 = target.y0.min(absorbed.y0);
        target.x1 = target.x1.max(absorbed.x1);
        target.y1 = target.y1.max(absorbed.y1);
        target.pixels += absorbed.pixels;
        target.edges += absorbed.edges;
        low
    }

    fn close(&mut self, slot: u32) {
        let done = self.stats[slot as usize];
        self.free.push(slot);
        if done.pixels < self.min_pixels || self.keep == 0 {
            return;
        }
        let entry = Reverse((done.pixels, done.y0, done.x0, done.y1, done.x1, done.edges));
        if self.kept.len() < self.keep {
            self.kept.push(entry);
        } else if self.kept.peek().is_some_and(|smallest| entry < *smallest) {
            self.kept.pop();
            self.kept.push(entry);
        }
    }

    fn seal(&mut self, finished: &[Run]) {
        for run in finished {
            let root = find(&mut self.parent, run.label);
            self.stats[root as usize].edges += run.x1 - run.x0 - run.below;
        }
    }

    fn end_row(&mut self, row: u32, current: &mut [Run]) {
        work::add((self.live.len() + current.len()) as u64);
        self.next.clear();
        for run in current.iter_mut() {
            run.label = find(&mut self.parent, run.label);
            if self.stamp[run.label as usize] != row + 1 {
                self.stamp[run.label as usize] = row + 1;
                self.next.push(run.label);
            }
        }
        for index in 0..self.live.len() {
            let slot = self.live[index];
            if self.parent[slot as usize] != slot {
                self.free.push(slot);
            } else if self.stamp[slot as usize] != row + 1 {
                self.close(slot);
            }
        }
        std::mem::swap(&mut self.live, &mut self.next);
    }
}

/// Finds the 8-connected components of the ink in one pass over the rows, merging the runs of a
/// row with the runs of the row above through a union-find over run labels. A label lives only
/// while its component touches the previous row and is then reused, so the memory follows the
/// width of the page and not the number of components. A closed component smaller than
/// `min_pixels` is dropped at once, and of the rest only the `keep` largest are returned, sorted
/// by position, so that a page full of noise yields what it can instead of failing.
pub(crate) fn extract(bits: &BitPage, min_pixels: u32, keep: usize) -> Vec<Component> {
    let mut sweep = Sweep {
        parent: Vec::new(),
        stats: Vec::new(),
        stamp: Vec::new(),
        free: Vec::new(),
        live: Vec::new(),
        next: Vec::new(),
        kept: BinaryHeap::new(),
        min_pixels,
        keep,
    };
    let mut previous: Vec<Run> = Vec::new();
    let mut current: Vec<Run> = Vec::new();
    for y in 0..bits.rows() {
        work::add(bits.words_per_row() as u64);
        runs_of_row(bits.row(y), bits.width, &mut current);
        let mut cursor = 0usize;
        for run in &mut current {
            work::add(1);
            while cursor < previous.len() && previous[cursor].x1 < run.x0 {
                cursor += 1;
            }
            let mut scan = cursor;
            let mut root: Option<u32> = None;
            let mut covered = 0;
            while scan < previous.len() && previous[scan].x0 <= run.x1 {
                let shared = run
                    .x1
                    .min(previous[scan].x1)
                    .saturating_sub(run.x0.max(previous[scan].x0));
                covered += shared;
                previous[scan].below += shared;
                let other = find(&mut sweep.parent, previous[scan].label);
                root = Some(match root {
                    None => other,
                    Some(kept) if kept == other => kept,
                    Some(kept) => {
                        work::add(1);
                        sweep.join(kept, other)
                    }
                });
                scan += 1;
            }
            cursor = scan.saturating_sub(1).max(cursor);
            let label = match root {
                Some(label) => label,
                None => sweep.open(run, y as u32),
            };
            let target = &mut sweep.stats[label as usize];
            target.x0 = target.x0.min(run.x0);
            target.x1 = target.x1.max(run.x1);
            target.y1 = y as u32 + 1;
            target.pixels += run.x1 - run.x0;
            target.edges += run.x1 - run.x0 - covered + 2;
            run.label = label;
        }
        sweep.seal(&previous);
        sweep.end_row(y as u32, &mut current);
        std::mem::swap(&mut previous, &mut current);
    }
    sweep.seal(&previous);
    for index in 0..sweep.live.len() {
        work::add(1);
        sweep.close(sweep.live[index]);
    }
    let mut found: Vec<Component> = sweep
        .kept
        .into_iter()
        .map(|Reverse((pixels, y0, x0, y1, x1, edges))| Component {
            x0,
            y0,
            x1,
            y1,
            pixels,
            edges,
        })
        .collect();
    found.sort_by_key(|c| (c.y0, c.x0, c.y1, c.x1));
    found
}

#[cfg(test)]
#[path = "components.test.rs"]
mod tests;
