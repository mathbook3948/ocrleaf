use crate::script::Kind;
use std::ops::Range;

const CELL_NEAR_PERCENT: (i32, i32) = (90, 110);
const CELL_INNER_PERCENT: (i32, i32) = (92, 108);
const HEIGHT_PERCENT: (i32, i32) = (88, 112);
const MIN_CELL_PITCHES: usize = 2;
const MIN_RUN: usize = 3;
const MIN_ANCHORED_RUN: usize = 2;
const MIN_LETTER_FILL_PERCENT: i32 = 46;
const MIN_DIGIT_FILL_PERCENT: i32 = 41;

/// The ink of one glyph of a reading, as the kind of its character and the columns it spans.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ink {
    pub(crate) kind: Kind,
    pub(crate) x0: i32,
    pub(crate) x1: i32,
}

impl Ink {
    fn centre(&self) -> i32 {
        self.x0 + self.x1
    }

    fn width(&self) -> i32 {
        self.x1 - self.x0
    }
}

/// Whether a kind is a letter or a digit that has a twin of the other form, which has the shape
/// of its twin so that only the cell it stands in tells them apart.
pub(crate) fn is_twin(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::AsciiLetter | Kind::AsciiDigit | Kind::WideLetter | Kind::WideDigit
    )
}

struct Grid {
    reference: i32,
    near: (i32, i32),
    inner: (i32, i32),
}

impl Grid {
    fn of(inks: &[Ink], height: i32) -> Option<Self> {
        if !inks.iter().any(|ink| on_cells(ink.kind)) {
            return None;
        }
        let mut pitches: Vec<i32> = inks
            .windows(2)
            .filter(|pair| pair.iter().all(|ink| on_cells(ink.kind)))
            .map(|pair| pair[1].centre() - pair[0].centre())
            .collect();
        pitches.sort_unstable();
        Some(match pitches.get(pitches.len() / 2) {
            Some(&reference) if pitches.len() >= MIN_CELL_PITCHES => Self {
                reference,
                near: CELL_NEAR_PERCENT,
                inner: CELL_INNER_PERCENT,
            },
            _ => Self {
                reference: 2 * height,
                near: HEIGHT_PERCENT,
                inner: HEIGHT_PERCENT,
            },
        })
    }

    fn within(&self, step: i32, (low, high): (i32, i32)) -> bool {
        step * 100 >= self.reference * low && step * 100 <= self.reference * high
    }

    fn beside(&self, ideograph: Option<&Ink>, step: impl Fn(&Ink) -> i32) -> Option<bool> {
        let ink = ideograph.filter(|ink| ink.kind == Kind::Ideographic)?;
        Some(self.within(step(ink), self.near))
    }

    fn holds(&self, inks: &[Ink], run: &Range<usize>) -> bool {
        let twins = &inks[run.clone()];
        let steps: Vec<i32> = twins
            .windows(2)
            .map(|pair| pair[1].centre() - pair[0].centre())
            .collect();
        let before = run
            .start
            .checked_sub(1)
            .and_then(|at| self.beside(inks.get(at), |ink| twins[0].centre() - ink.centre()));
        let after = self.beside(inks.get(run.end), |ink| {
            ink.centre() - twins[twins.len() - 1].centre()
        });
        let anchored = before == Some(true) || after == Some(true);
        let long_enough = twins.len() >= MIN_RUN || (twins.len() >= MIN_ANCHORED_RUN && anchored);
        long_enough
            && before != Some(false)
            && after != Some(false)
            && steps.iter().all(|&step| self.within(step, self.inner))
            && fills(twins, &steps)
    }
}

fn on_cells(kind: Kind) -> bool {
    matches!(kind, Kind::Ideographic | Kind::Hangul)
}

fn fills(twins: &[Ink], steps: &[i32]) -> bool {
    let pitch = steps.iter().sum::<i32>() / (2 * steps.len().max(1) as i32);
    let full = twins
        .iter()
        .filter(|ink| {
            let least = match ink.kind {
                Kind::AsciiDigit | Kind::WideDigit => MIN_DIGIT_FILL_PERCENT,
                _ => MIN_LETTER_FILL_PERCENT,
            };
            ink.width() * 100 >= least * pitch
        })
        .count();
    2 * full >= twins.len()
}

fn runs(inks: &[Ink]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < inks.len() {
        if !is_twin(inks[at].kind) {
            at += 1;
            continue;
        }
        let end = (at..inks.len())
            .find(|&next| !is_twin(inks[next].kind))
            .unwrap_or(inks.len());
        found.push(at..end);
        at = end;
    }
    found
}

/// Which glyphs belong to a run of letters or digits that stands on the full-width grid of the
/// ideographic characters and syllables of its line. A run is decided as a whole from the steps
/// between its glyph centers and the share of each cell its ink fills, so that a run is never
/// part full-width and part not. A line with no ideographic character or syllable has no grid, so
/// a run of digits in a table cell is never settled.
pub(crate) fn settled(inks: &[Ink], height: i32) -> Vec<bool> {
    let mut marks = vec![false; inks.len()];
    let Some(grid) = Grid::of(inks, height) else {
        return marks;
    };
    for run in runs(inks) {
        let held = grid.holds(inks, &run);
        marks[run].fill(held);
    }
    marks
}

#[cfg(test)]
#[path = "grid.test.rs"]
mod tests;
