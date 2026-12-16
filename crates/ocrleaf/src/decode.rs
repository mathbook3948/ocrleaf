use crate::bigram_file::Bigrams;
use crate::bigram_file::DecodeParams;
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
const GRID_MIN_PERCENT: i32 = 88;
const GRID_MAX_PERCENT: i32 = 112;
const MIN_TWIN_RUN: usize = 3;
const CELL_MIN_PERCENT: i32 = 90;
const CELL_MAX_PERCENT: i32 = 110;
const MIN_CELL_PITCHES: usize = 3;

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
    /// The cost in sixteenths of a bit of a character of each kind, from how many characters of
    /// the first reading of the line are of it.
    pub(crate) script: [u32; KINDS],
}

impl Spacing {
    pub(crate) fn new(word_gap: Option<i32>, pitch: i32, height: i32) -> Self {
        Self {
            word_gap,
            pitch,
            wide_gap: height * WIDE_GAP_PERCENT / 100,
            script: [0; KINDS],
        }
    }
}

fn kind_at(kinds: &[Kind], class: u32) -> Kind {
    kinds.get(class as usize).copied().unwrap_or(Kind::Latin)
}

fn without_evidence(first: &Placed, second: &Placed) -> bool {
    let both_wide = first.full_width && second.full_width;
    let ideographic = |glyph: &Placed| glyph.full_width || glyph.kind == Kind::Ideographic;
    ideographic(first)
        && ideographic(second)
        && (!both_wide || (first.kind == Kind::Ideographic && second.kind == Kind::Ideographic))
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

struct Placed {
    class: u32,
    kind: Kind,
    vote: Kind,
    full_width: bool,
    x0: i32,
    x1: i32,
}

fn centre(glyph: &Placed) -> i32 {
    glyph.x0 + glyph.x1
}

fn on_grid_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Ideographic
            | Kind::WideLetter
            | Kind::WideDigit
            | Kind::AsciiLetter
            | Kind::AsciiDigit
    )
}

fn twin_kind(kind: Kind) -> bool {
    matches!(kind, Kind::AsciiLetter | Kind::AsciiDigit)
}

fn cell_pitch(raw: &[Placed]) -> Option<i32> {
    let mut pitches: Vec<i32> = raw
        .windows(2)
        .filter(|pair| pair[0].kind == Kind::Ideographic && pair[1].kind == Kind::Ideographic)
        .map(|pair| centre(&pair[1]) - centre(&pair[0]))
        .collect();
    if pitches.len() < MIN_CELL_PITCHES {
        return None;
    }
    pitches.sort_unstable();
    Some(pitches[pitches.len() / 2])
}

fn grid_marks(raw: &[Placed], height: i32) -> Vec<bool> {
    let (reference, low, high) = match cell_pitch(raw) {
        Some(pitch) => (pitch, CELL_MIN_PERCENT, CELL_MAX_PERCENT),
        None => (2 * height, GRID_MIN_PERCENT, GRID_MAX_PERCENT),
    };
    let steps: Vec<Option<bool>> = raw
        .windows(2)
        .map(|pair| {
            let step = (centre(&pair[1]) - centre(&pair[0])) * 100;
            (on_grid_kind(pair[0].kind) && on_grid_kind(pair[1].kind))
                .then_some(step >= reference * low && step <= reference * high)
        })
        .collect();
    let marks: Vec<bool> = (0..raw.len())
        .map(|at| {
            let before = at.checked_sub(1).and_then(|step| steps[step]);
            let after = steps.get(at).copied().flatten();
            before != Some(false)
                && after != Some(false)
                && (before == Some(true) || after == Some(true))
        })
        .collect();
    let lettered = |at: usize| {
        marks.get(at).copied().unwrap_or(false)
            && matches!(
                raw[at].kind,
                Kind::AsciiLetter | Kind::AsciiDigit | Kind::WideLetter | Kind::WideDigit
            )
    };
    let mut anchored = vec![false; raw.len()];
    let mut start = 0;
    while start < raw.len() {
        let end = (start..raw.len())
            .find(|&at| !marks[at])
            .unwrap_or(raw.len());
        let twins = raw[start..end]
            .iter()
            .filter(|glyph| twin_kind(glyph.kind))
            .count();
        let held = twins >= MIN_TWIN_RUN || twins < end - start;
        anchored[start..end].fill(held);
        start = end + 1;
    }
    (0..raw.len())
        .map(|at| {
            marks[at]
                && (!twin_kind(raw[at].kind)
                    || (anchored[at]
                        && (at.checked_sub(1).is_some_and(lettered) || lettered(at + 1))))
        })
        .collect()
}

fn raw_placed(glyphs: impl Iterator<Item = (u32, i32, i32)>, kinds: &[Kind]) -> Vec<Placed> {
    glyphs
        .map(|(class, x0, x1)| Placed {
            class,
            kind: kind_at(kinds, class),
            vote: kind_at(kinds, class),
            full_width: matches!(kind_at(kinds, class), Kind::WideLetter | Kind::WideDigit),
            x0,
            x1,
        })
        .collect()
}

fn placed(scored: &[Scored], path: &[usize], kinds: &[Kind], height: i32) -> Vec<Placed> {
    let mut found = raw_placed(
        path.iter().map(|&index| {
            let class = scored[index]
                .recognition
                .as_ref()
                .map_or(0, |recognition| recognition.shortlist[0].class);
            (class, scored[index].edge.x0, scored[index].edge.x1)
        }),
        kinds,
    );
    let marks = grid_marks(&found, height);
    for (glyph, on_grid) in found.iter_mut().zip(marks) {
        glyph.vote = match glyph.kind {
            Kind::WideLetter | Kind::AsciiLetter if !on_grid || twin_kind(glyph.kind) => {
                Kind::Latin
            }
            Kind::WideDigit | Kind::AsciiDigit if !on_grid || twin_kind(glyph.kind) => {
                Kind::Neutral
            }
            kind if on_grid && !twin_kind(kind) => Kind::Ideographic,
            kind => kind,
        };
        glyph.kind = match glyph.kind {
            Kind::WideLetter | Kind::WideDigit | Kind::AsciiLetter | Kind::AsciiDigit
                if on_grid =>
            {
                Kind::Ideographic
            }
            Kind::WideLetter | Kind::AsciiLetter => Kind::Latin,
            Kind::WideDigit | Kind::AsciiDigit => Kind::Neutral,
            kind => kind,
        };
    }
    found
}

/// Puts the ASCII letters and digits of a reading that stand on the full-width grid of their
/// neighbours into the full-width forms that `wide_of` names, since the page shows those and the
/// decoder cannot tell a form from its twin by shape, so that the run is joined like the
/// ideographic characters beside it.
pub(crate) fn settle_grid(
    reading: &mut Reading,
    height: i32,
    kinds: &[Kind],
    wide_of: &dyn Fn(u32) -> Option<u32>,
) {
    let found = raw_placed(
        reading
            .chars
            .iter()
            .map(|&(class, edge)| (class, edge.x0, edge.x1)),
        kinds,
    );
    let marks = grid_marks(&found, height);
    for ((class, _), (glyph, on_grid)) in reading.chars.iter_mut().zip(found.iter().zip(marks)) {
        if on_grid && twin_kind(glyph.kind) {
            *class = wide_of(*class).unwrap_or(*class);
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

/// The spacing of a line, from the gaps between the characters of its first reading, with the
/// word gap `None` when the gaps do not fall into two groups, so that text with no spaces gets
/// none. A gap between two ideographic characters is no evidence, since only a full-width space
/// separates them.
pub(crate) fn spacing_of(
    scored: &[Scored],
    path: &[usize],
    height: i32,
    kinds: &[Kind],
    prior: [u32; KINDS],
) -> Spacing {
    let found = placed(scored, path, kinds, height);
    let pitch = syllable_pitch(&found);
    let mut gaps: Vec<i32> = found
        .windows(2)
        .filter(|pair| !without_evidence(&pair[0], &pair[1]))
        .map(|pair| {
            let before = Tail {
                class: pair[0].class,
                x0: pair[0].x0,
                x1: pair[0].x1,
            };
            separation(kinds, pitch, before, pair[1].class, pair[1].x0, pair[1].x1)
        })
        .collect();
    let floor = (height * MIN_WORD_GAP_PERCENT / 100).max(2);
    let ceiling = height * MAX_WORD_GAP_PERCENT / 100;
    let base = letter_gap(&gaps, pitch, height, floor);
    for gap in &mut gaps {
        *gap = (*gap).clamp(base, ceiling);
    }
    let word_gap = if gaps.len() < MIN_GAPS_FOR_CLUSTERS {
        (!gaps.is_empty()).then_some(fallback_gap(height).max(floor))
    } else {
        otsu(&mut gaps).and_then(|(threshold, low, high)| {
            let separated = high >= 2 * low + 2 && high >= floor;
            separated.then_some(threshold.max(floor))
        })
    };
    let mut spacing = Spacing::new(word_gap, pitch, height);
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
            counts[glyph.vote.index()] += 1;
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
        separation(self.kinds, self.spacing.pitch, before, class, x0, x1)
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

/// Reads a line by beam search over the lattice. An edge either holds one of its best few
/// candidates, whose cost is the distance with the context penalty and the geometry of the
/// edge plus what the language model says about the pair, or it is noise at a fixed cost.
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
                    if own > weights.reject() {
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
