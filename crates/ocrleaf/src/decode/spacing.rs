use crate::decode::Reading;
use crate::decode::Scored;
use crate::decode::kind_at;
use crate::grid;
use crate::grid::Ink;
use crate::lattice::Edge;
use crate::script::KINDS;
use crate::script::Kind;
use crate::script::tells_system;
use crate::template_file::Bearings;
use crate::template_file::SYSTEMS;

const MIN_GLYPHS_FOR_BAND: usize = 4;
const OVERSIZE_PERCENT: i32 = 125;
const MIN_WORD_GAP_PERCENT: i32 = 18;
const MAX_WORD_GAP_PERCENT: i32 = 90;
const MIN_LETTER_GAP_PERCENT: i32 = 9;
const LETTER_GAP_PERCENTILE: usize = 65;
const FALLBACK_GAP_PERCENT: i32 = 28;
const MIN_GAPS_FOR_CLUSTERS: usize = 4;
const MIN_PITCHES: usize = 5;
const PITCH_PERCENTILE: usize = 30;
const WIDE_GAP_PERCENT: i32 = 85;
const PITCHED_BEARING_MILLI: (i32, i32) = (-128, 127);
const MIN_SCRIPT_CHARS: usize = 3;
const DIGIT_WORD_PERCENT: i32 = 70;
const DIGIT_BREAK_PERCENT: i32 = 120;
const DIGIT_PITCH_PERCENTILE: usize = 25;
pub(super) const MARK_HEIGHT_PERCENT: i32 = 50;

fn log_scale(gap: i32) -> u64 {
    let value = (gap.max(0) + 1) as u32;
    let exponent = value.ilog2();
    u64::from(exponent) * 16 + u64::from(((value - (1 << exponent)) << 4) >> exponent)
}

fn otsu(gaps: &mut [i32]) -> Option<(i32, i32, i32)> {
    gaps.sort_unstable();
    let scaled: Vec<u64> = gaps.iter().map(|&gap| log_scale(gap)).collect();
    let total: u64 = scaled.iter().sum();
    let count = scaled.len() as u64;
    let mut best: Option<(u128, usize)> = None;
    let mut below = 0u64;
    for split in 1..scaled.len() {
        below += scaled[split - 1];
        if gaps[split - 1] == gaps[split] {
            continue;
        }
        let (n0, n1) = (split as u64, count - split as u64);
        let difference =
            i128::from(below) * i128::from(n1) - i128::from(total - below) * i128::from(n0);
        let score = (difference * difference) as u128 / (u128::from(n0) * u128::from(n1));
        if best.is_none_or(|(top, _)| score > top) {
            best = Some((score, split));
        }
    }
    let (_, split) = best?;
    let low_mean = gaps[..split].iter().map(|&g| i64::from(g)).sum::<i64>() / split as i64;
    let high_mean =
        gaps[split..].iter().map(|&g| i64::from(g)).sum::<i64>() / (gaps.len() - split) as i64;
    Some((
        (gaps[split - 1] + gaps[split] + 1) / 2,
        low_mean as i32,
        high_mean as i32,
    ))
}

/// The gap that separates words from letters when a line has too few gaps to tell them apart.
pub(crate) fn fallback_gap(height: i32) -> i32 {
    height * FALLBACK_GAP_PERCENT / 100
}

/// The last character of a reading, as its class, the columns its box spans, and whether it is
/// a digit one step of the digit pitch after the digit before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tail {
    pub(crate) class: u32,
    pub(crate) x0: i32,
    pub(crate) x1: i32,
    pub(crate) pitched: bool,
}

/// What the gaps of a line say about its spaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Spacing {
    /// The separation from which a gap is a word gap, or `None` for a line with no spaces.
    pub(crate) word_gap: Option<i32>,
    /// The distance between the centers of two neighbouring syllables of one word, which a line
    /// with too few syllables takes from its page, or zero when neither can tell.
    pub(crate) pitch: i32,
    /// The height of the text of the line, which stands for its em where a share of an em is
    /// turned into pixels.
    pub(crate) height: i32,
    /// The widest ink a syllable of the line can show, or zero when the line was not measured.
    pub(crate) cell: i32,
    /// The mean gap between two letters of one word, or zero when the gaps of the line did not
    /// fall into two groups.
    pub(crate) letter_gap: i32,
    /// The gap from which two ideographic characters are spaced, which only a full-width space
    /// leaves between them.
    pub(crate) wide_gap: i32,
    /// Whether the first reading of the line shows an ideographic character, whose cells the
    /// full-width characters of the line then stand in.
    pub(crate) cells: bool,
    /// The gap from which two digits are spaced, which is a share of the mean word gap between
    /// the characters of the line that are not both digits, or zero when the line has none.
    pub(crate) digit_gap: i32,
    /// The step from one digit to the next inside a number, or zero when the steps of the line
    /// show no break of it.
    pub(crate) digit_pitch: i32,
    /// The step between the digits of the line, whether or not the line shows it to be the pitch
    /// of a number, or zero for a line with no two digits side by side.
    pub(crate) digit_step: i32,
    /// The width of the widest digit of the line, or of the second widest on a line of three
    /// digits or more, where one glyph misread as a digit must not set it.
    pub(crate) digit_width: i32,
    /// Whether the line holds a number written in three parts or more with a dash between them,
    /// such as a telephone number or a date, which is no range.
    pub(crate) serial: bool,
    /// The digit pitch the line shows, for the page to judge a line with too few digits by.
    pub(crate) pitches: WordGaps,
    /// The pitch of the syllables that the line shows, for the page to measure a line with too
    /// few syllables by.
    pub(crate) syllables: WordGaps,
    /// The cost in sixteenths of a bit of a character of each kind, from how many characters of
    /// the first reading of the line are of it.
    pub(crate) script: [u32; KINDS],
    /// The cost in sixteenths of a bit of a character of each set of writing systems, from how
    /// many Han characters of each system the page has shown before the line.
    pub(crate) system: [u32; 1 << SYSTEMS],
    /// The word gaps that the line shows between characters that are not both digits, for the
    /// page to judge a line of digits alone by.
    pub(crate) words: WordGaps,
    /// Whether the line has no gap but those between digits, at the pitch of one number, and the
    /// page had shown no word gap yet to judge them by.
    pub(crate) undecided: bool,
}

/// What the lines of a page read so far tell a line too short to show it itself, each in
/// thousandths of a line height: the mean word gap and the mean pitch of the syllables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PageSpacing {
    pub(crate) word_gap: i32,
    pub(crate) syllable_pitch: i32,
}

/// The word gaps of the lines of a page, each as a thousandth of the height of its line, so
/// that lines of different sizes can be measured against one another.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct WordGaps {
    sum: i64,
    count: i64,
}

impl WordGaps {
    pub(crate) fn add(&mut self, other: WordGaps) {
        self.sum += other.sum;
        self.count += other.count;
    }

    /// The mean word gap in thousandths of a line height, or zero when none was shown.
    pub(crate) fn mean(&self) -> i32 {
        i32::try_from(self.sum / self.count.max(1)).unwrap_or(0)
    }
}

impl Spacing {
    /// Whether the script of the line is that of the characters that stand in cells: such a
    /// character costs less, by the script costs of the line, than a syllable and than a letter.
    pub(crate) fn is_set_in_cells(&self) -> bool {
        let [hangul, cells, letters, _] = self.script;
        cells < hangul && cells < letters
    }

    /// Takes the digit pitch of the page, given in thousandths of a line height, when the line
    /// shows none of its own and its digits step by about that pitch.
    pub(crate) fn take_page_pitch(&mut self, page_pitch: i32) {
        let pitch = page_pitch * self.height / 1000;
        if self.digit_pitch == 0
            && self.digit_step > 0
            && pitch > 0
            && !breaks_pitch(self.digit_step, pitch)
            && !breaks_pitch(pitch, self.digit_step)
        {
            self.digit_pitch = pitch;
        }
    }

    pub(crate) fn new(word_gap: Option<i32>, pitch: i32, height: i32) -> Self {
        Self {
            word_gap,
            pitch,
            height,
            cell: 0,
            letter_gap: 0,
            wide_gap: height * WIDE_GAP_PERCENT / 100,
            cells: false,
            digit_gap: 0,
            digit_pitch: 0,
            digit_step: 0,
            digit_width: 0,
            serial: false,
            pitches: WordGaps::default(),
            syllables: WordGaps::default(),
            script: [0; KINDS],
            system: [0; 1 << SYSTEMS],
            words: WordGaps::default(),
            undecided: false,
        }
    }
}

fn standing(glyph: &Placed) -> bool {
    glyph.kind.is_ideographic() || glyph.grid
}

fn without_evidence(first: &Placed, second: &Placed) -> bool {
    standing(first) && standing(second)
}

fn full_width(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Ideographic | Kind::WideMark | Kind::WideLetter | Kind::WideDigit
    )
}

pub(super) fn both_full_width(kinds: &[Kind], first: u32, second: u32) -> bool {
    full_width(kind_at(kinds, first)) && full_width(kind_at(kinds, second))
}

/// What the gap between two neighbours of a line is measured with: the kind and the side
/// bearings of every class, the pitch of the syllables of the line, and the height of its text.
/// A character on a line with a pitch gives up its bearing only within the bounds the one-byte
/// storage of earlier template files held. That is a kept limit and not a measure of the line:
/// a piece of a syllable read as a narrow full-width character would otherwise give up most of
/// a cell it does not stand in, and half of the pitch less its ink does not bound it either.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measure<'a> {
    pub(crate) kinds: &'a [Kind],
    pub(crate) bearings: Bearings<'a>,
    pub(crate) pitch: i32,
    pub(crate) height: i32,
}

impl Measure<'_> {
    pub(super) fn bearing(&self, class: u32, side: usize) -> i32 {
        self.bearings.of(class as usize, side) * self.height / 1000
    }

    fn room(
        &self,
        class: u32,
        width: i32,
        side: usize,
        beside_a_digit: bool,
        pitched: bool,
    ) -> i32 {
        let kind = kind_at(self.kinds, class);
        if kind == Kind::Hangul {
            (self.pitch - width).max(0) / 2
        } else if pitched || (is_digit_kind(kind) && beside_a_digit) {
            0
        } else {
            let (least, most) = PITCHED_BEARING_MILLI;
            self.bearings.of(class as usize, side).clamp(least, most) * self.height / 1000
        }
    }

    pub(super) fn separation(&self, before: Tail, class: u32, x0: i32, x1: i32) -> i32 {
        let (first, second) = (
            kind_at(self.kinds, before.class),
            kind_at(self.kinds, class),
        );
        if self.pitch == 0 {
            x0 - before.x1
        } else if first == Kind::Hangul && second == Kind::Hangul {
            ((x0 + x1) - (before.x0 + before.x1)) / 2 - self.pitch
        } else {
            let left = self.room(
                before.class,
                before.x1 - before.x0,
                1,
                is_digit_kind(second),
                before.pitched,
            );
            let right = self.room(class, x1 - x0, 0, is_digit_kind(first), false);
            x0 - before.x1 - left - right
        }
        .max(0)
    }
}

pub(super) fn is_digit_kind(kind: Kind) -> bool {
    matches!(kind, Kind::AsciiDigit | Kind::WideDigit)
}

pub(super) struct Placed {
    pub(super) class: u32,
    pub(super) kind: Kind,
    pub(super) grid: bool,
    pub(super) x0: i32,
    pub(super) x1: i32,
    pub(super) y0: i32,
    pub(super) y1: i32,
}

impl Placed {
    fn ink_height(&self) -> i32 {
        self.y1 - self.y0
    }

    fn is_digit(&self) -> bool {
        is_digit_kind(self.kind)
    }
}

fn raw_placed(
    glyphs: impl Iterator<Item = (u32, Edge)>,
    kinds: &[Kind],
    height: i32,
) -> Vec<Placed> {
    let mut found: Vec<Placed> = glyphs
        .map(|(class, edge)| Placed {
            class,
            kind: kind_at(kinds, class),
            grid: false,
            x0: edge.x0,
            x1: edge.x1,
            y0: edge.y0,
            y1: edge.y1,
        })
        .collect();
    let inks: Vec<Ink> = found
        .iter()
        .map(|glyph| Ink {
            kind: glyph.kind,
            x0: glyph.x0,
            x1: glyph.x1,
        })
        .collect();
    for (glyph, settled) in found.iter_mut().zip(grid::settled(&inks, height)) {
        glyph.grid = settled;
    }
    found
}

pub(super) fn placed(
    scored: &[Scored],
    path: &[usize],
    kinds: &[Kind],
    height: i32,
) -> Vec<Placed> {
    raw_placed(
        path.iter().map(|&index| {
            let class = scored[index]
                .recognition
                .as_ref()
                .map_or(0, |recognition| recognition.shortlist[0].class);
            (class, scored[index].edge)
        }),
        kinds,
        height,
    )
}

/// Puts each run of letters and digits of a reading into the forms its geometry shows, which
/// are the full-width forms when the run stands on the full-width grid and the ASCII forms when
/// it does not, since the decoder cannot tell a form from its twin by shape. A run is put into
/// one form whole, and `twin_of` names the class of the other form of a class. A full-width mark
/// is put into its ASCII form in a line that holds no ideographic character, since only such
/// characters set the cells a full-width mark stands in, unless `page` shows more ideographic
/// characters on the page so far than characters of any other script.
pub(crate) fn settle_grid(
    reading: &mut Reading,
    height: i32,
    kinds: &[Kind],
    page: [u32; KINDS],
    twin_of: &dyn Fn(u32) -> Option<u32>,
) {
    let found = raw_placed(reading.chars.iter().copied(), kinds, height);
    let ideographic = page[Kind::Ideographic.index()];
    let cells = found.iter().any(|glyph| glyph.kind == Kind::Ideographic)
        || (ideographic > page[Kind::Hangul.index()] && ideographic > page[Kind::Latin.index()]);
    for ((class, _), glyph) in reading.chars.iter_mut().zip(&found) {
        let wide = matches!(glyph.kind, Kind::WideLetter | Kind::WideDigit);
        let stray = glyph.kind == Kind::WideMark && !cells;
        if (grid::is_twin(glyph.kind) && glyph.grid != wide) || stray {
            *class = twin_of(*class).unwrap_or(*class);
        }
    }
}

fn syllable_pitch(found: &[Placed]) -> i32 {
    let mut pitches: Vec<i32> = found
        .windows(2)
        .filter(|pair| pair[0].kind == Kind::Hangul && pair[1].kind == Kind::Hangul)
        .map(|pair| ((pair[1].x0 + pair[1].x1) - (pair[0].x0 + pair[0].x1)) / 2)
        .collect();
    if pitches.len() < MIN_PITCHES {
        return 0;
    }
    pitches.sort_unstable();
    pitches[pitches.len() * PITCH_PERCENTILE / 100].max(0)
}

/// The widest ink a syllable can show on a line whose text is `height` tall, which is a square
/// cell made as wide as the line sets its syllables. The width that a line gives its syllables
/// is the middle one of the proportions of the syllables of its first reading, each against the
/// proportions `shape_of` gives for its class, so a line set in a wide face or stretched
/// sideways keeps its widest syllables. A line never counts as narrower than its classes, since
/// a syllable that took a mark into its edge only widens the measure.
pub(crate) fn syllable_cell(
    scored: &[Scored],
    path: &[usize],
    kinds: &[Kind],
    height: i32,
    shape_of: &dyn Fn(u32) -> (i32, i32),
) -> i32 {
    let mut stretches: Vec<i64> = path
        .iter()
        .filter_map(|&index| {
            let class = scored[index].recognition.as_ref()?.shortlist[0].class;
            let edge = scored[index].edge;
            let (wide, tall) = shape_of(class);
            let ink = i64::from(edge.y1 - edge.y0) * i64::from(wide);
            (kind_at(kinds, class) == Kind::Hangul && ink > 0)
                .then(|| i64::from(edge.width()) * i64::from(tall) * 1000 / ink)
        })
        .collect();
    stretches.sort_unstable();
    let stretch = stretches
        .get(stretches.len() / 2)
        .map_or(1000, |&middle| middle.max(1000));
    i32::try_from(i64::from(height) * stretch / 1000).unwrap_or(i32::MAX)
}

pub(super) fn digit_width(found: &[Placed]) -> i32 {
    let mut widths: Vec<i32> = found
        .iter()
        .filter(|glyph| glyph.is_digit())
        .map(|glyph| glyph.x1 - glyph.x0)
        .collect();
    widths.sort_unstable_by(|a, b| b.cmp(a));
    let witnessed = usize::from(widths.len() > 2);
    widths.get(witnessed).copied().unwrap_or(0)
}

pub(super) fn text_height(found: &[Placed], height: i32) -> i32 {
    if found.len() < MIN_GLYPHS_FOR_BAND {
        return height;
    }
    let mut heights: Vec<i32> = found.iter().map(Placed::ink_height).collect();
    heights.sort_unstable();
    let usual = heights[heights.len() * 3 / 4];
    let mut tops: Vec<i32> = found.iter().map(|glyph| glyph.y0).collect();
    tops.sort_unstable();
    let top = tops[tops.len() / 2];
    let mut bottoms: Vec<i32> = found.iter().map(|glyph| glyph.y1).collect();
    bottoms.sort_unstable();
    let bottom = bottoms[bottoms.len() / 2];
    let oversize = |glyph: &&Placed| {
        glyph.ink_height() * 100 > usual * OVERSIZE_PERCENT && glyph.y0 < top && glyph.y1 > bottom
    };
    let kept: Vec<&Placed> = found.iter().filter(|glyph| !oversize(glyph)).collect();
    let bodies: Vec<&Placed> = kept
        .iter()
        .copied()
        .filter(|glyph| glyph.ink_height() * 100 >= usual * MARK_HEIGHT_PERCENT)
        .collect();
    let lean = lean_of(&bodies);
    let (top, bottom) = kept
        .iter()
        .fold((i32::MAX, i32::MIN), |(top, bottom), glyph| {
            let drift = lean.drift(glyph);
            (top.min(glyph.y0 - drift), bottom.max(glyph.y1 - drift))
        });
    if top >= bottom {
        return height;
    }
    (bottom - top).min(height)
}

fn gap_bounds(height: i32) -> (i32, i32) {
    let floor = (height * MIN_WORD_GAP_PERCENT / 100).max(2);
    (floor, (height * MAX_WORD_GAP_PERCENT / 100).max(floor))
}

struct Lean {
    rise: i64,
    run: i64,
    middle: i64,
}

impl Lean {
    fn drift(&self, glyph: &Placed) -> i32 {
        if self.run == 0 {
            return 0;
        }
        let along = i64::from(glyph.x0 + glyph.x1) - self.middle;
        (2 * self.rise * along + self.run).div_euclid(2 * self.run) as i32
    }
}

fn lean_of(glyphs: &[&Placed]) -> Lean {
    let count = glyphs.len() as i64;
    let across = |glyph: &Placed| i64::from(glyph.x0 + glyph.x1);
    let down = |glyph: &Placed| i64::from(glyph.y0 + glyph.y1);
    let middle = glyphs.iter().map(|glyph| across(glyph)).sum::<i64>() / count.max(1);
    let level = glyphs.iter().map(|glyph| down(glyph)).sum::<i64>() / count.max(1);
    let (mut rise, mut run) = (0i64, 0i64);
    for glyph in glyphs {
        let along = across(glyph) - middle;
        rise += along * (down(glyph) - level);
        run += along * along;
    }
    Lean {
        rise,
        run: 2 * run,
        middle,
    }
}

pub(super) fn letter_gap(gaps: &[i32], pitch: i32, height: i32, floor: i32) -> i32 {
    let least = height * MIN_LETTER_GAP_PERCENT / 100;
    let widest = gaps.iter().copied().max().unwrap_or(0);
    let bound = floor.max(widest / 2);
    let mut letters: Vec<i32> = gaps.iter().copied().filter(|&gap| gap < bound).collect();
    letters.sort_unstable();
    let typical = if pitch > 0 {
        0
    } else {
        letters
            .get(letters.len() * LETTER_GAP_PERCENTILE / 100)
            .copied()
            .unwrap_or(0)
    };
    typical.clamp(least, floor).max(1)
}

pub(super) fn holds_a_serial(found: &[Placed]) -> bool {
    let is_dash = |before: &Placed, mark: &Placed, after: &Placed| {
        let beside = |digit: &Placed| {
            digit.is_digit() && mark.ink_height() * 100 <= MARK_HEIGHT_PERCENT * digit.ink_height()
        };
        mark.x1 - mark.x0 > mark.ink_height() && (beside(before) || beside(after))
    };
    let mut open = false;
    let mut digits = false;
    let mut reach = 0;
    for around in found.windows(3) {
        let glyph = &around[1];
        let gap = glyph.x0 - around[0].x1;
        if is_dash(&around[0], glyph, &around[2]) {
            if open && digits {
                return true;
            }
            open = true;
            digits = false;
            reach = reach.max(gap).max(around[2].x0 - glyph.x1);
        } else {
            let within = glyph.is_digit() && around[0].is_digit();
            if glyph.kind.tells_script() || gap > reach && !within {
                open = false;
                reach = 0;
            }
            digits |= glyph.is_digit();
        }
    }
    false
}

fn joined_digits(found: &[Placed]) -> Vec<bool> {
    let mut joined = vec![false; found.len().saturating_sub(1)];
    for at in 1..found.len().saturating_sub(1) {
        let (before, mark, after) = (&found[at - 1], &found[at], &found[at + 1]);
        if before.is_digit()
            && after.is_digit()
            && mark.ink_height() * 200
                <= MARK_HEIGHT_PERCENT * (before.ink_height() + after.ink_height())
        {
            joined[at - 1] = true;
            joined[at] = true;
        }
    }
    joined
}

pub(super) fn step_between(before_sum: i32, after_sum: i32) -> i32 {
    (after_sum - before_sum) / 2
}

pub(super) fn breaks_pitch(step: i32, pitch: i32) -> bool {
    step * 100 >= pitch * DIGIT_BREAK_PERCENT
}

struct DigitSteps {
    pitch: i32,
    broken: bool,
    count: usize,
    widest: i32,
}

fn digit_steps(found: &[Placed]) -> DigitSteps {
    let mut steps: Vec<i32> = found
        .windows(2)
        .filter(|pair| pair[0].is_digit() && pair[1].is_digit())
        .map(|pair| step_between(pair[0].x0 + pair[0].x1, pair[1].x0 + pair[1].x1))
        .collect();
    steps.sort_unstable();
    let pitch = steps
        .get(steps.len() * DIGIT_PITCH_PERCENTILE / 100)
        .copied()
        .unwrap_or(0);
    let widest = found
        .windows(2)
        .filter(|pair| pair[0].is_digit() && pair[1].is_digit())
        .flat_map(|pair| [pair[0].x1 - pair[0].x0, pair[1].x1 - pair[1].x0])
        .filter(|&width| width <= pitch)
        .max()
        .unwrap_or(0);
    DigitSteps {
        pitch,
        broken: steps.last().is_some_and(|&step| breaks_pitch(step, pitch)),
        count: steps.len(),
        widest,
    }
}

/// The spacing of a line, from the gaps between the characters of its first reading, with the
/// word gap `None` when the gaps do not fall into two groups, so that text with no spaces gets
/// none. A gap between two ideographic characters is no evidence, since only a full-width space
/// separates them, and neither is a gap beside a mark that joins two digits, such as the comma
/// of 12,500, whose ink is small beside the room around it. Digits stand on a fixed advance, so
/// a gap between two of them is judged against the height of their ink and not against the
/// height of the line, and a digit pair at the pitch of the numbers of its line is no space,
/// either because some step breaks that pitch, because most pairs sit under the digit gap, or
/// because the widest digit of the line that fits in that pitch leaves less than the digit gap of it unfilled,
/// so that a narrow 1 in 12 or 110 is not spaced from its neighbours. One pair of digits is
/// enough for either of the last two. A line whose only gaps lie between digits has no word gap of its own, so
/// it is judged against the mean word gap of the page, in thousandths of a line height, by the
/// same share of it that a digit gap of any other line is judged by, and a page that has shown
/// none leaves the line marked as undecided.
pub(crate) fn spacing_of(
    scored: &[Scored],
    path: &[usize],
    height: i32,
    kinds: &[Kind],
    bearings: Bearings,
    prior: [u32; KINDS],
    page: PageSpacing,
) -> Spacing {
    let found = placed(scored, path, kinds, height);
    let height = text_height(&found, height);
    let shown = syllable_pitch(&found);
    let pitch = if shown == 0 && found.iter().any(|glyph| glyph.kind == Kind::Hangul) {
        page.syllable_pitch * height / 1000
    } else {
        shown
    };
    let page_gap = page.word_gap;
    let cells = found.iter().any(|glyph| glyph.kind == Kind::Ideographic);
    let measure = Measure {
        kinds,
        bearings,
        pitch,
        height,
    };
    let joined = joined_digits(&found);
    let steps = digit_steps(&found);
    let digits = if steps.count >= 2 && steps.broken {
        steps.pitch
    } else {
        0
    };
    let evidence: Vec<(i32, bool, bool)> = found
        .windows(2)
        .enumerate()
        .filter(|(at, pair)| !joined[*at] && !without_evidence(&pair[0], &pair[1]))
        .map(|(_, pair)| {
            let before = Tail {
                class: pair[0].class,
                x0: pair[0].x0,
                x1: pair[0].x1,
                pitched: false,
            };
            let gap = measure.separation(before, pair[1].class, pair[1].x0, pair[1].x1);
            (gap, pair[0].is_digit(), pair[1].is_digit())
        })
        .collect();
    let mut gaps: Vec<i32> = evidence.iter().map(|&(gap, _, _)| gap).collect();
    let (floor, ceiling) = gap_bounds(height);
    let base = letter_gap(&gaps, pitch, height, floor);
    for gap in &mut gaps {
        *gap = (*gap).clamp(base, ceiling);
    }
    let wide = fallback_gap(height).max(floor);
    let only_a_digit_pair = evidence.iter().all(|&(_, first, second)| first && second);
    let two_glyphs =
        evidence.len() == 1 && evidence.iter().any(|&(_, first, second)| first || second);
    let digits_only = digits == 0 && (only_a_digit_pair || two_glyphs);
    let among_digits = digits == 0 && evidence.len() >= 2 && found.iter().all(Placed::is_digit);
    let judged_by_page = among_digits && page_gap > 0;
    let page_threshold = (page_gap * height * DIGIT_WORD_PERCENT / 100_000).max(floor);
    let of_cells = found
        .iter()
        .filter(|glyph| glyph.kind == Kind::Ideographic)
        .count();
    let in_cells = 2 * of_cells > found.len();
    let blurred_by_digits = !in_cells
        && steps.count > 0
        && evidence.iter().any(|&(_, first, second)| !first && !second);
    let mut letters = 0;
    let word_gap = if judged_by_page {
        Some(page_threshold)
    } else if digits_only {
        None
    } else if gaps.len() < MIN_GAPS_FOR_CLUSTERS {
        (!gaps.is_empty()).then_some(wide)
    } else {
        let all_wide = gaps.iter().all(|&gap| gap >= wide);
        match otsu(&mut gaps) {
            Some((threshold, low, high)) if high >= 2 * low + 2 && high >= floor => {
                letters = low;
                Some(threshold.max(floor))
            }
            _ => all_wide
                .then_some(wide)
                .or((page_gap > 0 && blurred_by_digits).then_some(page_threshold)),
        }
    };
    let mut spacing = Spacing::new(word_gap, pitch, height);
    spacing.digit_pitch = digits;
    spacing.letter_gap = letters;
    spacing.undecided = among_digits && page_gap == 0;
    if let Some(threshold) = word_gap.filter(|_| !judged_by_page) {
        let words: Vec<i32> = evidence
            .iter()
            .filter(|&&(gap, first, second)| !(first && second) && gap >= threshold)
            .map(|&(gap, _, _)| gap)
            .collect();
        let total: i32 = words.iter().sum();
        spacing.digit_gap = total * DIGIT_WORD_PERCENT / 100 / (words.len() as i32).max(1);
        spacing.words = WordGaps {
            sum: words
                .iter()
                .map(|&gap| i64::from(gap.min(ceiling)) * 1000 / i64::from(height.max(1)))
                .sum(),
            count: words.len() as i64,
        };
    }
    if judged_by_page {
        spacing.digit_gap = page_threshold;
    }
    let digit_pairs: Vec<i32> = evidence
        .iter()
        .filter(|&&(_, first, second)| first && second)
        .map(|&(gap, _, _)| gap)
        .collect();
    let closed = digit_pairs
        .iter()
        .filter(|&&gap| gap < spacing.digit_gap)
        .count();
    let filled = steps.pitch - steps.widest < spacing.digit_gap;
    if digits == 0 && steps.count >= 1 && (closed * 2 > digit_pairs.len() || filled) {
        spacing.digit_pitch = steps.pitch;
    }
    if shown > 0 {
        spacing.syllables = WordGaps {
            sum: i64::from(shown) * 1000 / i64::from(height.max(1)),
            count: 1,
        };
    }
    spacing.digit_step = steps.pitch;
    spacing.digit_width = digit_width(&found);
    spacing.serial = holds_a_serial(&found);
    if spacing.digit_pitch > 0 {
        spacing.pitches = WordGaps {
            sum: i64::from(spacing.digit_pitch) * 1000 / i64::from(height.max(1)),
            count: 1,
        };
    }
    spacing.script = script_costs(&found, prior);
    spacing.cells = cells;
    spacing
}

/// The cost of a character of each set of writing systems on a page that has shown `seen` Han
/// characters of each system: how many times fewer the best of its systems was seen than the one
/// seen most, in sixteenths of a bit. A character that every system writes, or none, costs
/// nothing.
pub(crate) fn system_costs(seen: [u32; SYSTEMS]) -> [u32; 1 << SYSTEMS] {
    let most = seen.into_iter().max().unwrap_or(0);
    std::array::from_fn(|systems| {
        if !tells_system(systems as u8) {
            return 0;
        }
        let best = (0..SYSTEMS)
            .filter(|system| systems >> system & 1 == 1)
            .map(|system| seen[system])
            .max()
            .unwrap_or(0);
        bits16(most.saturating_add(1)) - bits16(best.saturating_add(1))
    })
}

fn bits16(value: u32) -> u32 {
    let exponent = value.ilog2();
    exponent * 16 + (((value - (1 << exponent)) << 4) >> exponent)
}

fn script_costs(found: &[Placed], prior: [u32; KINDS]) -> [u32; KINDS] {
    let held = prior.iter().any(|&count| count > 0);
    if found.len() < MIN_SCRIPT_CHARS && !held {
        return [0; KINDS];
    }
    let mut counts = [1u32; KINDS];
    for (count, share) in counts.iter_mut().zip(prior) {
        *count += share;
    }
    if found.len() >= MIN_SCRIPT_CHARS {
        for glyph in found {
            if glyph.kind.tells_script() {
                counts[glyph.kind.index()] += 1;
            }
        }
    }
    let neutral = Kind::Neutral.index();
    let total = counts
        .iter()
        .enumerate()
        .filter(|&(kind, _)| kind != neutral)
        .map(|(_, count)| count)
        .sum::<u32>();
    let mut costs = counts.map(|count| bits16(total) - bits16(count.min(total)));
    costs[neutral] = 0;
    costs
}
