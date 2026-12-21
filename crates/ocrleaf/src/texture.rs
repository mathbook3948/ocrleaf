use std::collections::BTreeMap;

use crate::options::DEFAULT_MIN_PERMILLE;
use crate::stats::weighted_median;
use crate::work;

const POOR_PERMILLE: u32 = 430;
const LONG_LINE_GLYPHS: u32 = 12;
const REACH_PERCENT: f32 = 700.0;
const MIN_LINES: u32 = 4;
const TEXTURE_PERCENT: u32 = 75;
const HEIGHT_SPREAD_PERCENT: f32 = 30.0;

/// What reading one line told about whether it is text: where it sits in the page frame, how
/// tall it is, how many glyphs it read, how many of them are in words above the default
/// confidence floor, and how well they all matched their templates on average.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineRead {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) height: f32,
    pub(crate) glyphs: u32,
    pub(crate) kept: u32,
    pub(crate) permille: u32,
}

impl LineRead {
    fn is_long(&self) -> bool {
        self.glyphs > 1 && self.kept >= LONG_LINE_GLYPHS
    }

    fn stands_alone(&self) -> bool {
        let floor = u32::from(DEFAULT_MIN_PERMILLE);
        self.is_long() || (!self.is_poor() && self.kept * self.permille >= LONG_LINE_GLYPHS * floor)
    }

    fn is_poor(&self) -> bool {
        !self.is_long() && (self.glyphs == 1 || self.permille <= POOR_PERMILLE)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Tally {
    lines: u32,
    glyphs: u32,
    poor: u32,
    heights: f32,
    squares: f32,
}

impl Tally {
    fn add(&mut self, other: &Self) {
        self.lines += other.lines;
        self.glyphs += other.glyphs;
        self.poor += other.poor;
        self.heights += other.heights;
        self.squares += other.squares;
    }

    fn sizes_vary(&self) -> bool {
        let count = self.lines as f32;
        let mean = self.heights / count;
        let variance = self.squares / count - mean * mean;
        variance * 10_000.0 >= HEIGHT_SPREAD_PERCENT * HEIGHT_SPREAD_PERCENT * mean * mean
    }
}

/// Tells for each line whether it belongs to a texture, such as a photograph, paper grain, or
/// a drawing, which no text is in. A line is texture when the lines around it, within seven
/// line heights and itself among them, are poor matches of their templates for at least three
/// quarters of their glyphs, and their heights vary, with a standard deviation of 30 percent of
/// their mean or more, as the lines of one text never do. A line stands as text by itself when
/// it is long in glyphs of words above the default confidence floor, or when it matches well
/// and its kept glyphs match in sum as much as a long line at that floor does, as a caption
/// under a photograph does. So a short label that reads poorly beside real text is kept, a few
/// glyphs that happen to match well in the middle of a texture go with it, a long line of
/// unreadable words vouches for nothing, and the floor a caller sets never moves this judgement.
pub(crate) fn texture_lines(reads: &[LineRead]) -> Vec<bool> {
    let typical = weighted_median(
        reads
            .iter()
            .map(|read| (read.height.max(1.0) as u32, read.glyphs)),
    )
    .max(1) as f32;
    let cell_size = typical * REACH_PERCENT / 100.0;
    let cell = |read: &LineRead| {
        (
            (read.x / cell_size).floor() as i32,
            (read.y / cell_size).floor() as i32,
        )
    };
    let mut cells: BTreeMap<(i32, i32), Tally> = BTreeMap::new();
    for read in reads {
        work::add(1);
        let entry = cells.entry(cell(read)).or_default();
        entry.lines += 1;
        entry.glyphs += read.glyphs;
        entry.poor += if read.is_poor() { read.glyphs } else { 0 };
        entry.heights += read.height;
        entry.squares += read.height * read.height;
    }
    reads
        .iter()
        .map(|read| {
            work::add(1);
            if read.stands_alone() {
                return false;
            }
            let (cx, cy) = cell(read);
            let mut around = Tally::default();
            for x in cx - 1..=cx + 1 {
                for y in cy - 1..=cy + 1 {
                    if let Some(found) = cells.get(&(x, y)) {
                        around.add(found);
                    }
                }
            }
            around.lines >= MIN_LINES
                && around.poor * 100 >= TEXTURE_PERCENT * around.glyphs
                && around.sizes_vary()
        })
        .collect()
}

#[cfg(test)]
#[path = "texture.test.rs"]
mod tests;
