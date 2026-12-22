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
const CROSSING_PERCENT: u32 = 75;

/// What reading one line told about whether it is text: where its center sits in the page frame,
/// how wide and how tall it is, how many glyphs it read, how many of them are in words above the default
/// confidence floor, and how well they all matched their templates on average.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LineRead {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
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
    crossing: u32,
    heights: f32,
    squares: f32,
}

impl Tally {
    fn add(&mut self, other: &Self) {
        self.lines += other.lines;
        self.glyphs += other.glyphs;
        self.poor += other.poor;
        self.crossing += other.crossing;
        self.heights += other.heights;
        self.squares += other.squares;
    }

    fn lines_cross(&self) -> bool {
        self.crossing * 100 >= CROSSING_PERCENT * self.lines
    }

    fn sizes_vary(&self) -> bool {
        let count = self.lines as f32;
        let mean = self.heights / count;
        let variance = self.squares / count - mean * mean;
        variance * 10_000.0 >= HEIGHT_SPREAD_PERCENT * HEIGHT_SPREAD_PERCENT * mean * mean
    }
}

#[derive(Clone, Copy)]
struct Span {
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
}

impl Span {
    fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
}

struct Counts {
    sums: Vec<u32>,
}

impl Counts {
    fn new(len: usize) -> Self {
        Self {
            sums: vec![0; len + 1],
        }
    }

    fn change(&mut self, rank: usize, by: i32) {
        let mut at = rank + 1;
        while at < self.sums.len() {
            self.sums[at] = self.sums[at].wrapping_add_signed(by);
            at += at.isolate_lowest_one();
            work::add(1);
        }
    }

    fn below(&self, rank: usize) -> u32 {
        let (mut at, mut sum) = (rank, 0u32);
        while at > 0 {
            sum = sum.wrapping_add(self.sums[at]);
            at &= at - 1;
            work::add(1);
        }
        sum
    }
}

fn ranks(order: &[usize]) -> Vec<usize> {
    let mut ranks = vec![0; order.len()];
    for (rank, &index) in order.iter().enumerate() {
        ranks[index] = rank;
    }
    ranks
}

struct Sweep<'a> {
    spans: &'a [Span],
    by_top: Vec<usize>,
    by_left: Vec<usize>,
    by_right: Vec<usize>,
    left_rank: Vec<usize>,
    right_rank: Vec<usize>,
}

impl<'a> Sweep<'a> {
    fn new(spans: &'a [Span]) -> Self {
        let by_left = sorted(spans, |span| span.x0);
        let by_right = sorted(spans, |span| span.x1);
        Self {
            spans,
            by_top: sorted(spans, |span| span.y0),
            left_rank: ranks(&by_left),
            right_rank: ranks(&by_right),
            by_left,
            by_right,
        }
    }

    fn overlapping(&self, span: Span, lefts: &Counts, rights: &Counts) -> i64 {
        let started = self
            .by_left
            .partition_point(|&other| self.spans[other].x0 < span.x1);
        let ended = self
            .by_right
            .partition_point(|&other| self.spans[other].x1 <= span.x0);
        i64::from(lefts.below(started)) - i64::from(rights.below(ended))
    }

    fn crossed_by_an_earlier_top(&self, crossed: &mut [bool]) {
        let spans = self.spans;
        let by_bottom = sorted(spans, |span| span.y1);
        let (mut lefts, mut rights) = (Counts::new(spans.len()), Counts::new(spans.len()));
        let mut open = vec![false; spans.len()];
        let mut closed = 0;
        for &index in &self.by_top {
            let span = spans[index];
            while closed < spans.len() && spans[by_bottom[closed]].y1 <= span.y0 {
                let done = by_bottom[closed];
                if open[done] {
                    open[done] = false;
                    lefts.change(self.left_rank[done], -1);
                    rights.change(self.right_rank[done], -1);
                }
                closed += 1;
            }
            if span.is_empty() {
                continue;
            }
            crossed[index] = crossed[index] || self.overlapping(span, &lefts, &rights) > 0;
            open[index] = true;
            lefts.change(self.left_rank[index], 1);
            rights.change(self.right_rank[index], 1);
            work::add(1);
        }
    }

    fn crossed_by_a_top_inside(&self, crossed: &mut [bool]) {
        let spans = self.spans;
        let mut asks: Vec<(f32, usize, i64)> = spans
            .iter()
            .enumerate()
            .filter(|(_, span)| !span.is_empty())
            .flat_map(|(index, span)| [(span.y0, index, -1), (span.y1, index, 1)])
            .collect();
        asks.sort_by(|a, b| a.0.total_cmp(&b.0));
        work::add(asks.len() as u64);
        let (mut lefts, mut rights) = (Counts::new(spans.len()), Counts::new(spans.len()));
        let mut inside = vec![0i64; spans.len()];
        let mut begun = 0;
        for (limit, index, sign) in asks {
            while begun < spans.len() && spans[self.by_top[begun]].y0 < limit {
                let next = self.by_top[begun];
                if !spans[next].is_empty() {
                    lefts.change(self.left_rank[next], 1);
                    rights.change(self.right_rank[next], 1);
                }
                begun += 1;
            }
            inside[index] += sign * self.overlapping(spans[index], &lefts, &rights);
            work::add(1);
        }
        for (crossed, inside) in crossed.iter_mut().zip(inside) {
            *crossed = *crossed || inside > 1;
        }
    }
}

fn sorted(spans: &[Span], key: fn(&Span) -> f32) -> Vec<usize> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by(|&a, &b| key(&spans[a]).total_cmp(&key(&spans[b])));
    work::add(spans.len() as u64);
    order
}

fn crossing_lines(reads: &[LineRead]) -> Vec<bool> {
    let spans: Vec<Span> = reads
        .iter()
        .map(|read| Span {
            x0: read.x - read.width / 2.0,
            x1: read.x + read.width / 2.0,
            y0: read.y - read.height / 2.0,
            y1: read.y + read.height / 2.0,
        })
        .collect();
    let sweep = Sweep::new(&spans);
    let mut crossed = vec![false; reads.len()];
    sweep.crossed_by_an_earlier_top(&mut crossed);
    sweep.crossed_by_a_top_inside(&mut crossed);
    crossed
}

/// Tells for each line whether it belongs to a texture, such as a photograph, paper grain, or
/// a drawing, which no text is in. A line is texture when the lines around it, within seven
/// line heights and itself among them, are poor matches of their templates for at least three
/// quarters of their glyphs, and they do what the lines of one text never do: their heights
/// vary, with a standard deviation of 30 percent of their mean or more, or at least three
/// quarters of them run through another line of the page. A line stands as text by itself when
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
    let crossing = crossing_lines(reads);
    let mut cells: BTreeMap<(i32, i32), Tally> = BTreeMap::new();
    for (read, &crossing) in reads.iter().zip(&crossing) {
        work::add(1);
        let (cx, cy) = cell(read);
        let entry = cells.entry((cx, cy)).or_default();
        entry.lines += 1;
        entry.glyphs += read.glyphs;
        entry.poor += if read.is_poor() { read.glyphs } else { 0 };
        entry.crossing += u32::from(crossing);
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
                && (around.sizes_vary() || around.lines_cross())
        })
        .collect()
}

#[cfg(test)]
#[path = "texture.test.rs"]
mod tests;
