use crate::bigram_file::Bigrams;
use crate::bigram_file::DecodeParams;
use crate::decode::digits::DigitWidths;
use crate::decode::spacing::MARK_HEIGHT_PERCENT;
use crate::decode::spacing::Measure;
use crate::decode::spacing::Spacing;
use crate::decode::spacing::Tail;
use crate::decode::spacing::both_full_width;
use crate::decode::spacing::breaks_pitch;
use crate::decode::spacing::is_digit_kind;
use crate::decode::spacing::step_between;
use crate::lattice::Edge;
use crate::recognizer::APART_RUNS;
use crate::recognizer::Candidate;
use crate::recognizer::LineContext;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::script::Kind;
use crate::script::Systems;
use crate::template_file::BEARING_LEN;
use crate::template_file::Bearings;
use crate::template_file::REACH_LEN;
use crate::work;

pub(crate) mod digits;
pub(crate) mod spacing;

/// How many partial readings of a line the beam search keeps at every cut position.
pub(crate) const BEAM: usize = 6;
/// How many candidates of an edge the search tries.
pub(crate) const CANDIDATES: usize = 4;
const NO_TRACE: u32 = u32::MAX;
const JUNK: u32 = u32::MAX;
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
        inner + broad
    }

    pub(crate) fn reject(&self) -> i64 {
        i64::from(self.params.reject)
    }
}

/// The result of reading a line: the characters in order with the edges they came from, and,
/// for a reading of the beam search, the index of each of those edges among the scored ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reading {
    pub(crate) chars: Vec<(u32, Edge)>,
    pub(crate) distances: Vec<u32>,
    pub(crate) scored_at: Vec<u32>,
}

impl Reading {
    /// Keeps the characters whose edge `keep` accepts.
    pub(crate) fn retain(&mut self, keep: impl Fn(&Edge) -> bool) {
        let mut at = 0;
        let (distances, scored_at) = (&self.distances, &self.scored_at);
        let mut kept = Vec::with_capacity(distances.len());
        let mut kept_at = Vec::with_capacity(scored_at.len());
        self.chars.retain(|(_, edge)| {
            let held = keep(edge);
            if held {
                kept.push(distances.get(at).copied().unwrap_or(0));
                kept_at.extend(scored_at.get(at).copied());
            }
            at += 1;
            held
        });
        self.distances = kept;
        self.scored_at = kept_at;
    }
}

fn joined(join: u32, kinds: &[Kind], class: u32, edge: &Edge) -> i64 {
    if kind_at(kinds, class) == Kind::Hangul {
        return 0;
    }
    i64::from(join) * i64::from(edge.to - edge.from - 1)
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
                + joined(weights.params.join, kinds, top.class, &scored.edge)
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

/// The two most likely contexts of a line, with different baselines, estimated from the edges of
/// its first reading.
pub(crate) fn contexts_of(
    recognizer: &Recognizer,
    scored: &[Scored],
    path: &[usize],
    middle: bool,
) -> Vec<LineContext> {
    let glyphs: Vec<Recognition> = path
        .iter()
        .filter_map(|&index| scored[index].recognition)
        .collect();
    recognizer.calibrations(&glyphs, middle)
}

/// What every character read with the language model gets back: the share `params.relief` of
/// the typical distance of a glyph of the line, which is the median over the edges of its first
/// reading of the distance to the nearest class. Only a line read with the model takes it,
/// since nothing else charges its characters one by one.
pub(crate) fn relief_of(weights: &Weights, scored: &[Scored], path: &[usize]) -> i64 {
    let mut distances: Vec<i64> = path
        .iter()
        .filter_map(|&index| scored[index].recognition)
        .filter(|recognition| recognition.len > 0)
        .map(|recognition| weights.distance(recognition.shortlist[0].distance))
        .collect();
    if distances.is_empty() {
        return 0;
    }
    let middle = distances.len() / 2;
    let (_, typical, _) = distances.select_nth_unstable(middle);
    *typical * i64::from(weights.params.relief) / 100
}

impl Linker<'_> {
    fn back(&self, weights: &Weights, item: &Scored) -> i64 {
        item.ranked.items[..item.ranked.len.min(CANDIDATES)]
            .iter()
            .map(|candidate| weights.distance(candidate.distance))
            .min()
            .map_or(0, |nearest| nearest.min(self.relief))
    }
}

fn kind_at(kinds: &[Kind], class: u32) -> Kind {
    kinds.get(class as usize).copied().unwrap_or(Kind::Latin)
}

#[derive(Clone, Copy, Debug)]
struct Hypothesis {
    cost: i64,
    last: u32,
    last_x0: i32,
    last_x1: i32,
    last_pitched: bool,
    alone: bool,
    ranging: bool,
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
    pub(crate) reaches: &'a [u8],
    pub(crate) bearings: Bearings<'a>,
    pub(crate) typical: Option<[i32; BEARING_LEN]>,
    pub(crate) systems: &'a [u8],
    pub(crate) spacing: Spacing,
    pub(crate) space_gain: u32,
    pub(crate) lambda: u32,
    pub(crate) script_weight: u32,
    pub(crate) unseen_weight: u32,
    pub(crate) relief: i64,
    /// The runs of classes that are rare only inside a word, each as its first class and the one
    /// past its last.
    pub(crate) apart: [(u32, u32); APART_RUNS],
    /// The distance such a class pays beside a character of a word.
    pub(crate) rare: u32,
    /// The classes of the hyphen and of the en dash.
    pub(crate) dashes: [u32; 2],
    /// The class of the asterisk.
    pub(crate) asterisk: u32,
    /// The class of the underscore, which parts the words of a name.
    pub(crate) underscore: u32,
    /// The class of the digit zero, which the other nine follow.
    pub(crate) zero: u32,
    /// How wide the page draws its digits.
    pub(crate) digits: DigitWidths,
    /// The class the line above ended with, when the line may go on with its last word.
    pub(crate) above: Option<u32>,
}

impl Linker<'_> {
    fn systems_of(&self, class: u32) -> u8 {
        self.systems.get(class as usize).copied().unwrap_or(0)
    }

    fn systems_told_by(&self, class: u32) -> u8 {
        if kind_at(self.kinds, class).is_ideographic() {
            self.systems_of(class)
        } else {
            0
        }
    }

    fn ranges(&self, ranging: bool, last: u32, class: u32) -> bool {
        !self.spacing.serial
            && self.dashes.contains(&class)
            && (ranging || is_digit_kind(kind_at(self.kinds, last)))
    }

    fn shape_distance(&self, candidate: &Candidate, ranked: &Ranked) -> u32 {
        let farther = ranked.items[..ranked.len].iter().any(|other| {
            other.class != candidate.class
                && self.dashes.contains(&other.class)
                && other.distance < candidate.distance
        });
        if farther && ranked.farther_dash > 0 {
            ranked.farther_dash
        } else {
            candidate.distance
        }
    }

    fn digit_cost(&self, class: u32, recognition: Option<&Recognition>) -> i64 {
        recognition
            .filter(|_| kind_at(self.kinds, class) == Kind::AsciiDigit)
            .map_or(0, |found| {
                self.digits
                    .cost(class.wrapping_sub(self.zero) as usize, found.ink)
            })
    }

    fn stands_apart(&self, class: u32) -> bool {
        self.apart
            .iter()
            .any(|&(first, after)| (first..after).contains(&class))
    }

    fn is_of_a_word(&self, class: u32) -> bool {
        !self.stands_apart(class)
            && !matches!(kind_at(self.kinds, class), Kind::Neutral | Kind::WideMark)
    }

    fn holds_a_mark_past_its_cell(&self, class: u32, edge: &Edge, pieces: &[i32]) -> bool {
        let small = |node: u32| {
            pieces.get(node as usize).is_some_and(|&tall| {
                tall > 0 && tall * 100 < MARK_HEIGHT_PERCENT * self.spacing.height
            })
        };
        self.spacing.cell > 0
            && edge.width() > self.spacing.cell
            && edge.to > edge.from + 1
            && kind_at(self.kinds, class) == Kind::Hangul
            && (small(edge.from) || small(edge.to - 1))
    }

    pub(crate) fn script_cost(&self, class: u32) -> i64 {
        let kind = kind_at(self.kinds, class);
        let unseen = self
            .bigrams
            .is_some_and(|bigrams| bigrams.is_unseen(class) && class != self.asterisk)
            as i64
            * i64::from(self.unseen_weight);
        let systems = usize::from(self.systems_of(class));
        let script = self.spacing.script[kind.index()] + self.spacing.system[systems];
        i64::from(script) * i64::from(self.script_weight) / 16 + unseen
    }

    fn lm(&self, first: u32, second: u32) -> i64 {
        self.bigrams.map_or(0, |bigrams| {
            let parts = [self.asterisk, self.underscore].contains(&first);
            let first = if parts { bigrams.space() } else { first };
            let ends = second == self.underscore;
            let second = if ends { bigrams.space() } else { second };
            i64::from(bigrams.cost(first, second)) * i64::from(self.lambda) / 16
        })
    }

    fn proportional(&self, previous: u32, class: u32) -> bool {
        let letter = |class| {
            matches!(
                kind_at(self.kinds, class),
                Kind::AsciiLetter | Kind::Latin | Kind::Neutral
            )
        };
        self.spacing.pitch == 0 && letter(previous) && letter(class)
    }

    fn room(&self, previous: u32, class: u32) -> i64 {
        if !self.proportional(previous, class) {
            return 0;
        }
        let reach = |class: u32, side: usize| {
            self.reaches
                .get(REACH_LEN * class as usize + side)
                .map_or(0, |&reach| i64::from(reach))
        };
        (reach(previous, 1) + reach(class, 0)) * i64::from(self.spacing.height)
    }

    fn hidden(&self, previous: u32, class: u32) -> i64 {
        let Some(typical) = self.typical.filter(|_| self.proportional(previous, class)) else {
            return 0;
        };
        let short = |class: u32, side: usize| {
            if class as usize >= self.bearings.classes() {
                return 0;
            }
            i64::from((typical[side] - self.bearings.of(class as usize, side)).max(0))
        };
        (short(previous, 1) + short(class, 0)) * i64::from(self.spacing.height)
    }

    fn seen(&self, gap: i32, room: i64) -> i64 {
        let within = room.min(i64::from(self.spacing.letter_gap) * 1000);
        i64::from(gap) * 1000 + within + (room - within) / 2
    }

    fn gap_penalty(&self, threshold: Option<i32>, gap: i32, room: i64, spaced: bool) -> i64 {
        let Some(threshold) = threshold else {
            return if spaced { i64::MAX / 4 } else { 0 };
        };
        let threshold = i64::from(threshold).max(1);
        let seen = self.seen(gap, room);
        let miss = if spaced {
            threshold * 1000 - seen
        } else {
            seen - threshold * 1000
        };
        miss.max(0) * i64::from(self.space_gain) / threshold / 1000
    }

    /// Whether a character after `before` is a digit one step of the digit pitch after a digit.
    pub(crate) fn pitched(&self, before: Option<Tail>, class: u32, x0: i32, x1: i32) -> bool {
        before.is_some_and(|before| {
            is_digit_kind(kind_at(self.kinds, before.class))
                && is_digit_kind(kind_at(self.kinds, class))
                && self.spacing.digit_pitch > 0
                && !breaks_pitch(
                    step_between(before.x0 + before.x1, x0 + x1),
                    self.spacing.digit_pitch,
                )
        })
    }

    /// How far a character stands from the one before it, for `link`. A digit that follows
    /// another digit at the digit pitch of the line, and is followed by a character of another
    /// kind, is measured from the edge of its advance and not from its ink, since its step from
    /// the digit before shows it stands on a fixed advance, as a narrow 1 or 2 in 12 sits in the
    /// middle of its advance. A digit with no such neighbour is measured from its ink.
    pub(crate) fn gap(&self, before: Tail, class: u32, x0: i32, x1: i32) -> i32 {
        let measure = Measure {
            kinds: self.kinds,
            bearings: self.bearings,
            pitch: self.spacing.pitch,
            height: self.spacing.height,
        };
        if self.spacing.cells && both_full_width(self.kinds, before.class, class) {
            let room = measure.bearing(before.class, 1) + measure.bearing(class, 0);
            return (x0 - before.x1 - room).max(0);
        }
        let gap = measure.separation(before, class, x0, x1);
        let digits = is_digit_kind(kind_at(self.kinds, before.class))
            && is_digit_kind(kind_at(self.kinds, class));
        let step = step_between(before.x0 + before.x1, x0 + x1);
        let on_pitch =
            self.spacing.digit_pitch > 0 && !breaks_pitch(step, self.spacing.digit_pitch);
        if digits && (gap < self.spacing.digit_gap || on_pitch) {
            0
        } else if digits && self.spacing.digit_pitch == 0 && self.spacing.pitch > 0 {
            let widest = self.spacing.digit_width;
            let after = measure
                .bearing(before.class, 1)
                .max((widest - (before.x1 - before.x0)) / 2);
            let ahead = measure.bearing(class, 0).max((widest - (x1 - x0)) / 2);
            (gap - after - ahead).max(0)
        } else if digits {
            gap
        } else {
            let room = if before.pitched {
                (self.spacing.digit_pitch - (before.x1 - before.x0)).max(0) / 2
            } else {
                0
            };
            (gap - room).max(0)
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
            let seen = self.seen(gap, self.hidden(previous, class));
            return (
                0,
                threshold.is_some_and(|threshold| seen >= i64::from(threshold) * 1000),
            );
        };
        if ideographic && gap < self.spacing.wide_gap {
            return (self.lm(previous, class), false);
        }
        let space = bigrams.space();
        let hidden = self.hidden(previous, class);
        let joined = self.lm(previous, class) + self.gap_penalty(threshold, gap, hidden, false);
        let room = self.room(previous, class);
        let spaced = self.lm(previous, space)
            + self.lm(space, class)
            + self.gap_penalty(threshold, gap, room, true);
        if spaced < joined {
            (spaced, true)
        } else {
            (joined, false)
        }
    }

    fn start(&self, class: u32) -> i64 {
        self.bigrams.map_or(0, |bigrams| {
            let fresh = self.lm(bigrams.space(), class);
            self.above.map_or(fresh, |above| {
                let ended = self.lm(above, bigrams.space());
                (ended + fresh).min(self.lm(above, class))
            })
        })
    }

    fn end(&self, class: u32) -> i64 {
        self.bigrams
            .map_or(0, |bigrams| self.lm(class, bigrams.space()))
    }
}

fn prune(list: &mut Vec<Hypothesis>, keyed: bool) {
    list.sort_by_key(|h| {
        (
            if keyed { h.last } else { 0 },
            h.alone,
            h.ranging,
            h.cost,
            h.trace,
        )
    });
    list.dedup_by_key(|h| (if keyed { h.last } else { 0 }, h.alone, h.ranging));
    list.sort_by_key(|h| (h.cost, h.last, h.trace));
    list.truncate(BEAM);
}

fn splits_a_letter(kinds: &[Kind], class: u32, edge: &Edge) -> bool {
    edge.gap_squared > 0 && matches!(kind_at(kinds, class), Kind::AsciiLetter | Kind::AsciiDigit)
}

/// Reads a line by beam search over the lattice, as [`beam_with_cost`] does, without its cost.
#[cfg(test)]
pub(crate) fn beam(weights: &Weights, linker: &Linker, scored: &[Scored], nodes: usize) -> Reading {
    beam_with_cost(weights, linker, scored, nodes).0
}

/// Reads a line by beam search over the lattice. An edge either holds one of its best few
/// candidates, whose cost is the distance with the context penalty and the geometry of the
/// edge plus what the language model says about the pair, or it is noise at a fixed cost.
/// An ASCII letter or digit is never read from an edge that holds an empty column, since such
/// a character is one piece across its width in every font. A Hangul syllable is never read from
/// an edge wider than the syllable cell of the line, which [`spacing::syllable_cell`] measures,
/// when the piece at either end of the edge is less than half as tall as the text of the line,
/// since such an edge holds a syllable and a mark beside it. Of the hyphen and the en dash, the
/// one that the shape ranks farther keeps the distance of its own shape in a run of dashes after a
/// digit, where a range and a number look alike, unless the line holds a number in three parts or
/// more, which is no range. A character gets the relief of the
/// linker back, though never more than the distance of the nearest candidate of its edge, and so
/// does each piece left as noise: a stroke that sits on some class at no distance earns
/// nothing, and a line of nothing but noise, whose typical distance is large, does not turn
/// its pieces into characters. Returns the reading with its cost before the relief, which readings of one line
/// under other contexts are compared by: each context flatters the reading that fits it, and
/// the relief would add a lean toward the context that cut the line into more characters.
pub(crate) fn beam_with_cost(
    weights: &Weights,
    linker: &Linker,
    scored: &[Scored],
    nodes: usize,
) -> (Reading, i64) {
    let keyed = linker.bigrams.is_some();
    let join = if keyed {
        weights.params.model_join
    } else {
        weights.params.join
    };
    let space = linker.bigrams.map_or(u32::MAX, |b| b.space());
    let mut outgoing: Vec<Vec<usize>> = vec![Vec::new(); nodes + 1];
    for (index, item) in scored.iter().enumerate() {
        outgoing[item.edge.from as usize].push(index);
    }
    let mut pieces: Vec<i32> = vec![0; nodes];
    for item in scored
        .iter()
        .filter(|item| item.edge.to == item.edge.from + 1)
    {
        if let Some(piece) = pieces.get_mut(item.edge.from as usize) {
            *piece = item.edge.y1 - item.edge.y0;
        }
    }
    let mut steps: Vec<Step> = Vec::new();
    let mut at_node: Vec<Vec<Hypothesis>> = vec![Vec::new(); nodes + 1];
    at_node[0].push(Hypothesis {
        cost: 0,
        last: space,
        last_x0: i32::MIN,
        last_x1: i32::MIN,
        last_pitched: false,
        alone: false,
        ranging: false,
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
                let junk_cost = (weights.reject() + i64::from(weights.params.junk) - linker.relief)
                    .max(0)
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
                    last_pitched: hypothesis.last_pitched,
                    alone: hypothesis.alone,
                    ranging: hypothesis.ranging,
                    trace: steps.len() as u32 - 1,
                });
                let back = linker.back(weights, item);
                for candidate in &item.ranked.items[..item.ranked.len.min(CANDIDATES)] {
                    let ranging =
                        linker.ranges(hypothesis.ranging, hypothesis.last, candidate.class);
                    let own = weights.distance(if ranging {
                        linker.shape_distance(candidate, &item.ranked)
                    } else {
                        candidate.distance
                    }) + linker.digit_cost(candidate.class, item.recognition.as_ref());
                    let apart = linker.stands_apart(candidate.class);
                    let prior = weights.distance(linker.rare) * i64::from(apart);
                    if own - prior > weights.reject()
                        || splits_a_letter(linker.kinds, candidate.class, &item.edge)
                        || linker.holds_a_mark_past_its_cell(candidate.class, &item.edge, &pieces)
                    {
                        continue;
                    }
                    let before = (hypothesis.last_x1 != i32::MIN).then_some(Tail {
                        class: hypothesis.last,
                        x0: hypothesis.last_x0,
                        x1: hypothesis.last_x1,
                        pitched: hypothesis.last_pitched,
                    });
                    let (link, spaced) = match before {
                        None => (linker.start(candidate.class), true),
                        Some(before) => {
                            let gap =
                                linker.gap(before, candidate.class, item.edge.x0, item.edge.x1);
                            linker.link(hypothesis.last, candidate.class, gap)
                        }
                    };
                    let after_a_word = apart && !spaced && linker.is_of_a_word(hypothesis.last);
                    let before_a_word =
                        hypothesis.alone && !spaced && linker.is_of_a_word(candidate.class);
                    let alone = apart && !after_a_word;
                    let rare = weights.distance(linker.rare)
                        * (i64::from(before_a_word) - i64::from(alone));
                    steps.push(Step {
                        previous: hypothesis.trace,
                        edge: index as u32,
                        class: candidate.class,
                        distance: candidate.distance,
                    });
                    at_node[target].push(Hypothesis {
                        cost: hypothesis.cost + own - back
                            + geometry
                            + link
                            + joined(join, linker.kinds, candidate.class, &item.edge)
                            + linker.script_cost(candidate.class)
                            + rare,
                        last: candidate.class,
                        last_x0: item.edge.x0,
                        last_x1: item.edge.x1,
                        last_pitched: linker.pitched(
                            before,
                            candidate.class,
                            item.edge.x0,
                            item.edge.x1,
                        ),
                        alone,
                        ranging,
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
        return (Reading::default(), 0);
    };
    let total = finish(winner);
    let mut chars = Vec::new();
    let mut distances = Vec::new();
    let mut scored_at = Vec::new();
    let mut relieved = 0;
    let noise = weights.reject() + i64::from(weights.params.junk);
    let mut trace = winner.trace;
    while trace != NO_TRACE {
        let step = steps[trace as usize];
        if step.class == JUNK {
            let edge = scored[step.edge as usize].edge;
            relieved += noise.min(linker.relief) * i64::from(edge.to - edge.from);
        } else {
            relieved += linker.back(weights, &scored[step.edge as usize]);
            chars.push((step.class, scored[step.edge as usize].edge));
            distances.push(step.distance);
            scored_at.push(step.edge);
        }
        trace = step.previous;
    }
    chars.reverse();
    distances.reverse();
    scored_at.reverse();
    (
        Reading {
            chars,
            distances,
            scored_at,
        },
        total + relieved,
    )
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
    pub(crate) width_sum: u32,
    pub(crate) chars: u32,
    pub(crate) systems: Systems,
    /// The class of its last character.
    pub(crate) last: u32,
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
                word.width_sum += (edge.x1 - edge.x0).max(0) as u32;
                word.chars += 1;
                word.systems.add(linker.systems_told_by(class));
                word.last = class;
            }
            _ => {
                let mut systems = Systems::default();
                systems.add(linker.systems_told_by(class));
                words.push(Word {
                    text: char_of(class).to_string(),
                    x0: edge.x0,
                    y0: edge.y0,
                    x1: edge.x1,
                    y1: edge.y1,
                    distance_sum: distance,
                    width_sum: (edge.x1 - edge.x0).max(0) as u32,
                    chars: 1,
                    systems,
                    last: class,
                });
            }
        }
        *previous = Some(Tail {
            class,
            x0: edge.x0,
            x1: edge.x1,
            pitched: linker.pitched(*previous, class, edge.x0, edge.x1),
        });
    }
}

#[cfg(test)]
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
