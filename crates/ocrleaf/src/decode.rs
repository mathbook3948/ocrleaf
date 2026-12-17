use crate::bigram_file::Bigrams;
use crate::bigram_file::DecodeParams;
use crate::grid;
use crate::grid::Ink;
use crate::lattice::Edge;
use crate::recognizer::LineContext;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::script::KINDS;
use crate::script::Kind;
use crate::work;

/// How many partial readings of a line the beam search keeps at every cut position.
pub(crate) const BEAM: usize = 6;
/// How many candidates of an edge the search tries.
pub(crate) const CANDIDATES: usize = 4;
const MIN_GLYPHS_FOR_BAND: usize = 4;
const OVERSIZE_PERCENT: i32 = 125;
const NO_TRACE: u32 = u32::MAX;
const JUNK: u32 = u32::MAX;
const MIN_WORD_GAP_PERCENT: i32 = 18;
const MAX_WORD_GAP_PERCENT: i32 = 90;
const MIN_LETTER_GAP_PERCENT: i32 = 9;
const LETTER_GAP_PERCENTILE: usize = 65;
const FALLBACK_GAP_PERCENT: i32 = 28;
const MIN_GAPS_FOR_CLUSTERS: usize = 4;
const MIN_PITCHES: usize = 5;
const PITCH_PERCENTILE: usize = 30;
const WIDE_GAP_PERCENT: i32 = 85;
const MIN_SCRIPT_CHARS: usize = 3;
const DIGIT_WORD_PERCENT: i32 = 70;
const DIGIT_BREAK_PERCENT: i32 = 120;
const DIGIT_PITCH_PERCENTILE: usize = 25;
const MARK_HEIGHT_PERCENT: i32 = 50;

/// An edge with what the recognizer found in it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Scored {
    pub(crate) edge: Edge,
    pub(crate) recognition: Option<Recognition>,
    pub(crate) ranked: Ranked,
}

/// What the decoder needs to turn distances into costs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weights {
    pub(crate) params: DecodeParams,
    pub(crate) unit_x256: u32,
    pub(crate) height: i32,
}

impl Weights {
    pub(crate) fn distance(&self, distance: u32) -> i64 {
        let unit = i64::from(self.unit_x256);
        i64::from(distance) * 16 * 65_536 / (unit * unit)
    }

    fn geometry(&self, edge: &Edge) -> i64 {
        let height = i64::from(self.height).max(1);
        let squared = height * height;
        let wide = (i64::from(edge.width()) - height * 11 / 10).max(0);
        let inner = i64::from(self.params.inner_gap) * edge.gap_squared as i64 / squared;
        let broad = i64::from(self.params.wide) * wide * wide / squared;
        i64::from(self.params.edge) + inner + broad
    }

    fn joined(&self, kinds: &[Kind], class: u32, edge: &Edge) -> i64 {
        if kind_at(kinds, class) == Kind::Hangul {
            return 0;
        }
        i64::from(self.params.join) * i64::from(edge.to - edge.from - 1)
    }

    pub(crate) fn reject(&self) -> i64 {
        i64::from(self.params.reject)
    }
}

/// The result of reading a line: the characters in order with the edges they came from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) chars: Vec<(u32, Edge)>,
    pub(crate) distances: Vec<u32>,
}

impl Reading {
    /// Keeps the characters whose edge `keep` accepts.
    pub(crate) fn retain(&mut self, keep: impl Fn(&Edge) -> bool) {
        let mut at = 0;
        let distances = &self.distances;
        let mut kept = Vec::with_capacity(distances.len());
        self.chars.retain(|(_, edge)| {
            let held = keep(edge);
            if held {
                kept.push(distances.get(at).copied().unwrap_or(0));
            }
            at += 1;
            held
        });
        self.distances = kept;
    }
}

fn plain_cost(weights: &Weights, kinds: &[Kind], scored: &Scored) -> i64 {
    let geometry = weights.geometry(&scored.edge);
    let reject = (weights.reject() + i64::from(weights.params.junk))
        * i64::from(scored.edge.to - scored.edge.from);
    let best = scored
        .recognition
        .as_ref()
        .filter(|recognition| recognition.len > 0)
        .map(|recognition| recognition.shortlist[0]);
    match best {
        Some(top) if weights.distance(top.distance) <= weights.reject() => {
            weights.distance(top.distance)
                + geometry
                + weights.joined(kinds, top.class, &scored.edge)
        }
        _ => reject + geometry,
    }
}

/// The cheapest way through the lattice by shape alone, as the edges of the path that hold a
/// character. It is the first reading of a line, from which its context and gaps are estimated.
pub(crate) fn first_pass(
    weights: &Weights,
    kinds: &[Kind],
    scored: &[Scored],
    nodes: usize,
) -> Vec<usize> {
    let mut best = vec![i64::MAX; nodes + 1];
    let mut came: Vec<Option<usize>> = vec![None; nodes + 1];
    best[0] = 0;
    let mut order: Vec<usize> = (0..scored.len()).collect();
    order.sort_by_key(|&index| (scored[index].edge.to, scored[index].edge.from, index));
    for &index in &order {
        work::add(1);
        let edge = &scored[index].edge;
        let from = best[edge.from as usize];
        if from == i64::MAX {
            continue;
        }
        let total = from + plain_cost(weights, kinds, &scored[index]);
        if total < best[edge.to as usize] {
            best[edge.to as usize] = total;
            came[edge.to as usize] = Some(index);
        }
    }
    let mut path = Vec::new();
    let mut node = nodes;
    while let Some(index) = came[node] {
        let accepted = scored[index]
            .recognition
            .as_ref()
            .is_some_and(|recognition| {
                recognition.len > 0
                    && weights.distance(recognition.shortlist[0].distance) <= weights.reject()
            });
        if accepted {
            path.push(index);
        }
        node = scored[index].edge.from as usize;
    }
    path.reverse();
    path
}

/// The context of a line estimated from the edges of its first reading.
pub(crate) fn context_of(
    recognizer: &Recognizer,
    scored: &[Scored],
    path: &[usize],
) -> Option<LineContext> {
    let glyphs: Vec<Recognition> = path
        .iter()
        .filter_map(|&index| scored[index].recognition)
        .collect();
    recognizer.calibrate(&glyphs)
}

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

/// The last character of a reading, as its class and the columns its box spans.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tail {
    pub(crate) class: u32,
    pub(crate) x0: i32,
    pub(crate) x1: i32,
}

/// What the gaps of a line say about its spaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Spacing {
    /// The separation from which a gap is a word gap, or `None` for a line with no spaces.
    pub(crate) word_gap: Option<i32>,
    /// The distance between the centers of two neighbouring syllables of one word, or zero when
    /// the line has too few syllables to tell.
    pub(crate) pitch: i32,
    /// The gap from which two ideographic characters are spaced, which only a full-width space
    /// leaves between them.
    pub(crate) wide_gap: i32,
    /// The gap from which two digits are spaced, which is a share of the mean word gap between
    /// the characters of the line that are not both digits, or zero when the line has none.
    pub(crate) digit_gap: i32,
    /// The step from one digit to the next inside a number, or zero when the steps of the line
    /// show no break of it.
    pub(crate) digit_pitch: i32,
    /// The cost in sixteenths of a bit of a character of each kind, from how many characters of
    /// the first reading of the line are of it.
    pub(crate) script: [u32; KINDS],
    /// The word gaps that the line shows between characters that are not both digits, for the
    /// page to judge a line of digits alone by.
    pub(crate) words: WordGaps,
    /// Whether the line has no gap but those between digits, at the pitch of one number, and the
    /// page had shown no word gap yet to judge them by.
    pub(crate) undecided: bool,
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
    pub(crate) fn new(word_gap: Option<i32>, pitch: i32, height: i32) -> Self {
        Self {
            word_gap,
            pitch,
            wide_gap: height * WIDE_GAP_PERCENT / 100,
            digit_gap: 0,
            digit_pitch: 0,
            script: [0; KINDS],
            words: WordGaps::default(),
            undecided: false,
        }
    }
}

fn kind_at(kinds: &[Kind], class: u32) -> Kind {
    kinds.get(class as usize).copied().unwrap_or(Kind::Latin)
}

fn standing(glyph: &Placed) -> bool {
    glyph.kind == Kind::Ideographic || glyph.grid
}

fn without_evidence(first: &Placed, second: &Placed) -> bool {
    standing(first) && standing(second)
}

fn both_full_width(kinds: &[Kind], first: u32, second: u32) -> bool {
    let wide = |class| {
        matches!(
            kind_at(kinds, class),
            Kind::Ideographic | Kind::WideLetter | Kind::WideDigit
        )
    };
    wide(first) && wide(second)
}

fn separation(kinds: &[Kind], pitch: i32, before: Tail, class: u32, x0: i32, x1: i32) -> i32 {
    if pitch > 0
        && kind_at(kinds, before.class) == Kind::Hangul
        && kind_at(kinds, class) == Kind::Hangul
    {
        ((x0 + x1) - (before.x0 + before.x1)) / 2 - pitch
    } else {
        x0 - before.x1
    }
    .max(0)
}

fn is_digit_kind(kind: Kind) -> bool {
    matches!(kind, Kind::AsciiDigit | Kind::WideDigit)
}

struct Placed {
    class: u32,
    kind: Kind,
    grid: bool,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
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

fn placed(scored: &[Scored], path: &[usize], kinds: &[Kind], height: i32) -> Vec<Placed> {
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
/// one form whole, and `twin_of` names the class of the other form of a class.
pub(crate) fn settle_grid(
    reading: &mut Reading,
    height: i32,
    kinds: &[Kind],
    twin_of: &dyn Fn(u32) -> Option<u32>,
) {
    let found = raw_placed(reading.chars.iter().copied(), kinds, height);
    for ((class, _), glyph) in reading.chars.iter_mut().zip(&found) {
        let wide = matches!(glyph.kind, Kind::WideLetter | Kind::WideDigit);
        if grid::is_twin(glyph.kind) && glyph.grid != wide {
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

fn text_height(found: &[Placed], height: i32) -> i32 {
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
    let kept = found.iter().filter(|glyph| !oversize(glyph));
    let (top, bottom) = kept.fold((i32::MAX, i32::MIN), |(top, bottom), glyph| {
        (top.min(glyph.y0), bottom.max(glyph.y1))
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

fn letter_gap(gaps: &[i32], pitch: i32, height: i32, floor: i32) -> i32 {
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

fn step_between(before_sum: i32, after_sum: i32) -> i32 {
    (after_sum - before_sum) / 2
}

fn breaks_pitch(step: i32, pitch: i32) -> bool {
    step * 100 >= pitch * DIGIT_BREAK_PERCENT
}

fn digit_pitch(found: &[Placed]) -> i32 {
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
    let broken = steps.last().is_some_and(|&step| breaks_pitch(step, pitch));
    if steps.len() >= 2 && broken { pitch } else { 0 }
}

/// The spacing of a line, from the gaps between the characters of its first reading, with the
/// word gap `None` when the gaps do not fall into two groups, so that text with no spaces gets
/// none. A gap between two ideographic characters is no evidence, since only a full-width space
/// separates them, and neither is a gap beside a mark that joins two digits, such as the comma
/// of 12,500, whose ink is small beside the room around it. Digits stand on a fixed advance, so
/// a gap between two of them is judged against the height of their ink and not against the
/// height of the line. A line whose only gaps lie between digits has no word gap of its own, so
/// it is judged against the mean word gap of the page, in thousandths of a line height, by the
/// same share of it that a digit gap of any other line is judged by, and a page that has shown
/// none leaves the line marked as undecided.
pub(crate) fn spacing_of(
    scored: &[Scored],
    path: &[usize],
    height: i32,
    kinds: &[Kind],
    prior: [u32; KINDS],
    page_gap: i32,
) -> Spacing {
    let found = placed(scored, path, kinds, height);
    let height = text_height(&found, height);
    let pitch = syllable_pitch(&found);
    let joined = joined_digits(&found);
    let digits = digit_pitch(&found);
    let evidence: Vec<(i32, bool, bool)> = found
        .windows(2)
        .enumerate()
        .filter(|(at, pair)| !joined[*at] && !without_evidence(&pair[0], &pair[1]))
        .map(|(_, pair)| {
            let before = Tail {
                class: pair[0].class,
                x0: pair[0].x0,
                x1: pair[0].x1,
            };
            let gap = separation(kinds, pitch, before, pair[1].class, pair[1].x0, pair[1].x1);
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
                Some(threshold.max(floor))
            }
            _ => all_wide.then_some(wide),
        }
    };
    let mut spacing = Spacing::new(word_gap, pitch, height);
    spacing.digit_pitch = digits;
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
    spacing.script = script_costs(&found, prior);
    spacing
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
            counts[glyph.kind.index()] += 1;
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

#[derive(Clone, Copy, Debug)]
struct Hypothesis {
    cost: i64,
    last: u32,
    last_x0: i32,
    last_x1: i32,
    trace: u32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Step {
    previous: u32,
    edge: u32,
    class: u32,
    distance: u32,
}

/// The bytes of one step of the beam search.
pub(crate) const STEP_BYTES: usize = size_of::<Step>();
/// The most steps the beam search keeps for one edge: each hypothesis at its start extends it
/// as noise and as each of the best candidates.
pub(crate) const STEPS_PER_EDGE: usize = BEAM * (1 + CANDIDATES);

/// What the language model and the word gap of a line say about the text between two characters.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Linker<'a> {
    pub(crate) bigrams: Option<&'a Bigrams<'a>>,
    pub(crate) kinds: &'a [Kind],
    pub(crate) spacing: Spacing,
    pub(crate) space_gain: u32,
    pub(crate) lambda: u32,
    pub(crate) script_weight: u32,
    pub(crate) unseen_weight: u32,
}

impl Linker<'_> {
    pub(crate) fn script_cost(&self, class: u32) -> i64 {
        let kind = kind_at(self.kinds, class);
        let unseen = self.bigrams.is_some_and(|bigrams| bigrams.is_unseen(class)) as i64
            * i64::from(self.unseen_weight);
        i64::from(self.spacing.script[kind.index()]) * i64::from(self.script_weight) / 16 + unseen
    }

    fn lm(&self, first: u32, second: u32) -> i64 {
        self.bigrams.map_or(0, |bigrams| {
            i64::from(bigrams.cost(first, second)) * i64::from(self.lambda) / 16
        })
    }

    fn gap_penalty(&self, threshold: Option<i32>, gap: i32, spaced: bool) -> i64 {
        let Some(threshold) = threshold else {
            return if spaced { i64::MAX / 4 } else { 0 };
        };
        let threshold = i64::from(threshold).max(1);
        let miss = if spaced {
            threshold - i64::from(gap)
        } else {
            i64::from(gap) - threshold
        };
        miss.max(0) * i64::from(self.space_gain) / threshold
    }

    /// How far a character stands from the one before it, for `link`.
    pub(crate) fn gap(&self, before: Tail, class: u32, x0: i32, x1: i32) -> i32 {
        let gap = separation(self.kinds, self.spacing.pitch, before, class, x0, x1);
        let digits = is_digit_kind(kind_at(self.kinds, before.class))
            && is_digit_kind(kind_at(self.kinds, class));
        let step = step_between(before.x0 + before.x1, x0 + x1);
        let on_pitch =
            self.spacing.digit_pitch > 0 && !breaks_pitch(step, self.spacing.digit_pitch);
        if digits && (gap < self.spacing.digit_gap || on_pitch) {
            0
        } else {
            gap
        }
    }

    /// The cost and the spacing of putting a character after another across a gap. Two
    /// ideographic characters are spaced only across a gap as wide as a full-width space, and
    /// then the language model decides, since a character that was dropped leaves such a gap too.
    pub(crate) fn link(&self, previous: u32, class: u32, gap: i32) -> (i64, bool) {
        let ideographic = both_full_width(self.kinds, previous, class);
        let threshold = if ideographic {
            Some(self.spacing.wide_gap)
        } else {
            self.spacing.word_gap
        };
        let Some(bigrams) = self.bigrams else {
            return (0, threshold.is_some_and(|threshold| gap >= threshold));
        };
        if ideographic && gap < self.spacing.wide_gap {
            return (self.lm(previous, class), false);
        }
        let space = bigrams.space();
        let joined = self.lm(previous, class) + self.gap_penalty(threshold, gap, false);
        let spaced = self.lm(previous, space)
            + self.lm(space, class)
            + self.gap_penalty(threshold, gap, true);
        if spaced < joined {
            (spaced, true)
        } else {
            (joined, false)
        }
    }

    fn start(&self, class: u32) -> i64 {
        self.bigrams
            .map_or(0, |bigrams| self.lm(bigrams.space(), class))
    }

    fn end(&self, class: u32) -> i64 {
        self.bigrams
            .map_or(0, |bigrams| self.lm(class, bigrams.space()))
    }
}

fn prune(list: &mut Vec<Hypothesis>, keyed: bool) {
    list.sort_by_key(|h| (if keyed { h.last } else { 0 }, h.cost, h.trace));
    list.dedup_by_key(|h| if keyed { h.last } else { 0 });
    list.sort_by_key(|h| (h.cost, h.last, h.trace));
    list.truncate(BEAM);
}

fn splits_a_letter(kinds: &[Kind], class: u32, edge: &Edge) -> bool {
    edge.gap_squared > 0 && matches!(kind_at(kinds, class), Kind::AsciiLetter | Kind::AsciiDigit)
}

/// Reads a line by beam search over the lattice. An edge either holds one of its best few
/// candidates, whose cost is the distance with the context penalty and the geometry of the
/// edge plus what the language model says about the pair, or it is noise at a fixed cost.
/// An ASCII letter or digit is never read from an edge that holds an empty column, since such
/// a character is one piece across its width in every font.
pub(crate) fn beam(weights: &Weights, linker: &Linker, scored: &[Scored], nodes: usize) -> Reading {
    let keyed = linker.bigrams.is_some();
    let space = linker.bigrams.map_or(u32::MAX, |b| b.space());
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); nodes + 1];
    for (index, item) in scored.iter().enumerate() {
        outgoing[item.edge.from as usize].push(index);
    }
    let mut steps: Vec<Step> = Vec::new();
    let mut at_node: Vec<Vec<Hypothesis>> = vec![Vec::new(); nodes + 1];
    at_node[0].push(Hypothesis {
        cost: 0,
        last: space,
        last_x0: i32::MIN,
        last_x1: i32::MIN,
        trace: NO_TRACE,
    });
    for node in 0..=nodes {
        let mut list = std::mem::take(&mut at_node[node]);
        prune(&mut list, keyed);
        if node == nodes {
            at_node[node] = list;
            break;
        }
        for hypothesis in &list {
            for &index in &outgoing[node] {
                work::add(1);
                let item = &scored[index];
                let geometry = weights.geometry(&item.edge);
                let target = item.edge.to as usize;
                let junk_cost = (weights.reject() + i64::from(weights.params.junk))
                    * i64::from(item.edge.to - item.edge.from)
                    + geometry;
                steps.push(Step {
                    previous: hypothesis.trace,
                    edge: index as u32,
                    class: JUNK,
                    distance: 0,
                });
                at_node[target].push(Hypothesis {
                    cost: hypothesis.cost + junk_cost,
                    last: hypothesis.last,
                    last_x0: hypothesis.last_x0,
                    last_x1: hypothesis.last_x1,
                    trace: steps.len() as u32 - 1,
                });
                for candidate in &item.ranked.items[..item.ranked.len.min(CANDIDATES)] {
                    let own = weights.distance(candidate.distance);
                    if own > weights.reject()
                        || splits_a_letter(linker.kinds, candidate.class, &item.edge)
                    {
                        continue;
                    }
                    let link = if hypothesis.last_x1 == i32::MIN {
                        linker.start(candidate.class)
                    } else {
                        let before = Tail {
                            class: hypothesis.last,
                            x0: hypothesis.last_x0,
                            x1: hypothesis.last_x1,
                        };
                        let gap = linker.gap(before, candidate.class, item.edge.x0, item.edge.x1);
                        linker.link(hypothesis.last, candidate.class, gap).0
                    };
                    steps.push(Step {
                        previous: hypothesis.trace,
                        edge: index as u32,
                        class: candidate.class,
                        distance: candidate.distance,
                    });
                    at_node[target].push(Hypothesis {
                        cost: hypothesis.cost
                            + own
                            + geometry
                            + link
                            + weights.joined(linker.kinds, candidate.class, &item.edge)
                            + linker.script_cost(candidate.class),
                        last: candidate.class,
                        last_x0: item.edge.x0,
                        last_x1: item.edge.x1,
                        trace: steps.len() as u32 - 1,
                    });
                }
            }
        }
    }
    let finish = |h: &Hypothesis| {
        h.cost
            + if h.last_x1 == i32::MIN || h.last == space {
                0
            } else {
                linker.end(h.last)
            }
    };
    let Some(winner) = at_node[nodes]
        .iter()
        .min_by_key(|h| (finish(h), h.last, h.trace))
    else {
        return Reading::default();
    };
    let mut chars = Vec::new();
    let mut distances = Vec::new();
    let mut trace = winner.trace;
    while trace != NO_TRACE {
        let step = steps[trace as usize];
        if step.class != JUNK {
            chars.push((step.class, scored[step.edge as usize].edge));
            distances.push(step.distance);
        }
        trace = step.previous;
    }
    chars.reverse();
    distances.reverse();
    Reading { chars, distances }
}

/// One word of a reading: its text, the box of its characters in the line's deskewed frame, and
/// the sum of the template distances of its characters.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Word {
    pub(crate) text: String,
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) x1: i32,
    pub(crate) y1: i32,
    pub(crate) distance_sum: u64,
    pub(crate) chars: u32,
}

/// Adds the characters of a reading to words that end in the character `previous` names, and
/// leaves `previous` at the last character added. A reading that continues another one joins its last word unless the gap calls for a space.
pub(crate) fn append_words(
    words: &mut Vec<Word>,
    previous: &mut Option<Tail>,
    reading: &Reading,
    linker: &Linker,
    char_of: &dyn Fn(u32) -> char,
) {
    for (index, &(class, edge)) in reading.chars.iter().enumerate() {
        let distance = u64::from(reading.distances.get(index).copied().unwrap_or(0));
        let spaced = previous.is_none_or(|before| {
            let gap = linker.gap(before, class, edge.x0, edge.x1);
            linker.link(before.class, class, gap).1
        });
        match words.last_mut() {
            Some(word) if !spaced => {
                word.text.push(char_of(class));
                word.x0 = word.x0.min(edge.x0);
                word.y0 = word.y0.min(edge.y0);
                word.x1 = word.x1.max(edge.x1);
                word.y1 = word.y1.max(edge.y1);
                word.distance_sum += distance;
                word.chars += 1;
            }
            _ => words.push(Word {
                text: char_of(class).to_string(),
                x0: edge.x0,
                y0: edge.y0,
                x1: edge.x1,
                y1: edge.y1,
                distance_sum: distance,
                chars: 1,
            }),
        }
        *previous = Some(Tail {
            class,
            x0: edge.x0,
            x1: edge.x1,
        });
    }
}

#[cfg(any(test, feature = "build"))]
/// The characters of a reading as text, with a space where the gap and the language model call
/// for one.
pub(crate) fn text_of(reading: &Reading, linker: &Linker, char_of: &dyn Fn(u32) -> char) -> String {
    let mut words = Vec::new();
    append_words(&mut words, &mut None, reading, linker, char_of);
    let texts: Vec<String> = words.into_iter().map(|word| word.text).collect();
    texts.join(" ")
}

#[cfg(test)]
#[path = "decode.test.rs"]
mod tests;
