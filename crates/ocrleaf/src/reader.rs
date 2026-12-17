use crate::bigram_file::BigramError;
use crate::bigram_file::Bigrams;
use crate::bitmap::BitPage;
use crate::budget::Exceeded;
use crate::budget::Governor;
use crate::components::MAX_COMPONENTS;
use crate::decode;
use crate::decode::Linker;
use crate::decode::Reading;
use crate::decode::Scored;
use crate::decode::Spacing;
use crate::decode::Tail;
use crate::decode::Weights;
use crate::decode::WordGaps;
use crate::error::StageError;
#[cfg(test)]
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lattice;
use crate::lines;
use crate::lines::Line;
use crate::pipeline;
use crate::pipeline::Layout;
use crate::recognizer::Candidate;
use crate::recognizer::InkBox;
use crate::recognizer::OUTPUT;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::rules;
use crate::rules::Split;
use crate::script;
use crate::script::KINDS;
use crate::script::Kind;
use crate::script::Tally;
use crate::shapes::FloatBox;
use crate::template_file::TemplateError;
use crate::text;
use crate::text::Text;
use crate::texture;
use crate::texture::LineRead;
use crate::trig::Frame;

const EMBEDDED: &[u8] = include_bytes!("../data/bigram.bin");
pub(crate) const MAX_PAGE_EDGES: usize = 40_000;
const MAX_PAGE_PRIMITIVES: usize = 4 * MAX_PAGE_EDGES;
const LINE_EDGES_PER_PRIMITIVE: usize = 4;
pub(crate) const WINDOW: usize = 512;
const OVERLAP: usize = 64;
const PAGE_SCRIPT_MASS: u32 = 16;
const GLYPH_REJECT: i64 = 7000;
const ORIENTATION_LINES: usize = 6;
const ORIENTATION_GLYPHS: usize = 5;
const ORIENTATION_KEEP_PERCENT: u64 = 90;
const ORIENTATION_TURNED_PERCENT: u64 = 80;
const ORIENTATION_DECISIVE_PERCENT: u64 = 75;
const ORIENTATION_CONFIDENT_COST: i64 = 2500;
const ORIENTATION_SURE_PERCENT: u64 = 50;

/// Why a page could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ReadError {
    /// A stage refused the page.
    Stage(StageError),
    /// The embedded templates are damaged.
    Templates(TemplateError),
    /// The embedded bigram table is damaged.
    Bigrams(BigramError),
    /// The page needs more than a limit allows.
    Limit(Exceeded),
}

impl From<Exceeded> for ReadError {
    fn from(exceeded: Exceeded) -> Self {
        Self::Limit(exceeded)
    }
}

impl From<StageError> for ReadError {
    fn from(error: StageError) -> Self {
        Self::Stage(error)
    }
}

/// What a read does besides recognizing the glyphs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReadOptions {
    pub(crate) language_model: bool,
    pub(crate) orientation: bool,
    pub(crate) min_permille: u16,
    pub(crate) max_components: usize,
    pub(crate) script_prior: [u32; KINDS],
    pub(crate) page_gap: i32,
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            language_model: true,
            orientation: true,
            min_permille: 0,
            max_components: MAX_COMPONENTS,
            script_prior: [0; KINDS],
            page_gap: 0,
        }
    }
}

/// An upper bound on the bytes one text component costs through the component, skew, line, and
/// orientation stages together.
pub(crate) const COMPONENT_BYTES: usize = 384;
/// An upper bound on the bytes of the component sweep for each column of the page.
pub(crate) const SWEEP_COLUMN_BYTES: usize = 96;
/// An upper bound on the bytes one primitive costs while its window is decoded.
pub(crate) const PRIMITIVE_BYTES: usize = 256;
/// An upper bound on the bytes one primitive costs for as long as its line is read, which is the
/// primitive itself and the part that cut it.
pub(crate) const LINE_PRIMITIVE_BYTES: usize = 64;
/// An upper bound on the bytes the words of a line hold for each of its primitives, since a line
/// has at most one word and one character for each primitive: the word vector, its copy with the
/// confidences, and the text.
pub(crate) const LINE_WORD_BYTES: usize = 3 * size_of::<(decode::Word, u16)>() + 32;
/// An upper bound on the bytes of the glyphs a chunk of a line read by shape holds.
pub(crate) const SHAPE_CHUNK_BYTES: usize =
    WINDOW * (size_of::<lattice::Edge>() + 2 * size_of::<Recognition>());
/// An upper bound on the bytes one edge of a line costs, through its recognition, its ranking,
/// and the steps the beam search keeps.
pub(crate) const EDGE_BYTES: usize = 2 * size_of::<lattice::Edge>()
    + size_of::<Scored>()
    + 2 * decode::STEPS_PER_EDGE * decode::STEP_BYTES;
/// An upper bound on the bytes of the work arrays of one line for each of its columns.
pub(crate) const COLUMN_BYTES: usize = 3 * size_of::<i32>() + 4;
/// An upper bound on the bytes a line holds besides what grows with its columns and edges.
pub(crate) const LINE_BYTES: usize = 16 << 10;

/// The recognizer and the language model, with the work areas allocated once.
#[derive(Debug)]
pub(crate) struct Engine<'a> {
    pub(crate) recognizer: Recognizer<'a>,
    pub(crate) bigrams: Bigrams<'a>,
    kinds: Vec<Kind>,
    pub(crate) params: crate::bigram_file::DecodeParams,
    gaps: PageGaps,
}

#[derive(Clone, Copy, Debug, Default)]
struct PageGaps {
    shown: WordGaps,
    waiting: bool,
}

/// What one page may still spend on reading with the beam search. Every page starts with a new
/// one, so what a page reads never depends on the pages read before it. A line the budget cannot
/// cover is still read, by shape alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageBudget {
    edges: usize,
    primitives: usize,
}

impl PageBudget {
    pub(crate) fn new() -> Self {
        Self {
            edges: MAX_PAGE_EDGES,
            primitives: MAX_PAGE_PRIMITIVES,
        }
    }

    fn take_primitives(&mut self, count: usize) -> bool {
        if count > self.primitives {
            return false;
        }
        self.primitives -= count;
        true
    }
}

/// The packed page and the frame its lines are read in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sheet<'p> {
    pub(crate) bits: &'p BitPage,
    pub(crate) frame: Frame,
    pub(crate) scale: Scale,
}

struct Piece {
    reading: Reading,
    spacing: Spacing,
}

fn shifted(mut reading: Reading, offset: u32) -> Reading {
    for (_, edge) in &mut reading.chars {
        edge.from += offset;
        edge.to += offset;
    }
    reading
}

fn cut_between(held: &Piece, next: &Piece, from: u32, to: u32) -> u32 {
    let middle = (from + to) / 2;
    let starts: Vec<u32> = next
        .reading
        .chars
        .iter()
        .map(|(_, edge)| edge.from)
        .collect();
    held.reading
        .chars
        .iter()
        .map(|(_, edge)| edge.to)
        .filter(|&node| node > from && node < to && starts.binary_search(&node).is_ok())
        .min_by_key(|&node| (node.abs_diff(middle), node))
        .unwrap_or(middle)
}

fn covers_ends(segmented: &lattice::Segmented, edge: &lattice::Edge, ink: InkBox) -> bool {
    let first = &segmented.primitives[edge.from as usize];
    let last = &segmented.primitives[edge.to as usize - 1];
    ink.x0 < first.x1 && ink.x1 > last.x0
}

fn empty_ranked() -> Ranked {
    Ranked {
        items: [Candidate::default(); OUTPUT],
        len: 0,
    }
}

impl Engine<'static> {
    /// The heap bytes [`Engine::new`] will hold, read from the embedded templates before anything
    /// is allocated.
    pub(crate) fn embedded_bytes() -> Result<usize, ReadError> {
        let classes = Recognizer::embedded_classes().map_err(ReadError::Templates)?;
        Ok(Engine::heap_bytes(classes))
    }

    /// A reader over the templates and the bigram table built into the crate.
    pub(crate) fn new() -> Result<Self, ReadError> {
        let recognizer = Recognizer::new().map_err(ReadError::Templates)?;
        Self::with_bigrams(recognizer, EMBEDDED)
    }
}

impl<'a> Engine<'a> {
    /// The heap bytes an engine over `classes` template classes holds: the recognizer and the
    /// script of each class. The bigram table is read in place and holds nothing.
    pub(crate) const fn heap_bytes(classes: usize) -> usize {
        Recognizer::heap_bytes(classes) + classes * size_of::<Kind>()
    }

    pub(crate) fn with_bigrams(
        recognizer: Recognizer<'a>,
        bigrams: &'a [u8],
    ) -> Result<Self, ReadError> {
        let bigrams =
            Bigrams::parse(bigrams, recognizer.templates().chars()).map_err(ReadError::Bigrams)?;
        let templates = recognizer.templates();
        let kinds = (0..templates.classes)
            .map(|class| script::kind_of(templates.char_of(class)))
            .collect();
        Ok(Self {
            params: bigrams.params,
            bigrams,
            kinds,
            recognizer,
            gaps: PageGaps::default(),
        })
    }

    fn weights(&self, height: i32) -> Weights {
        Weights {
            params: self.params,
            unit_x256: self.recognizer.templates().unit_x256,
            height,
        }
    }

    /// Recognizes the edges of a run of primitives and charges `governor` for them. The run gets
    /// every edge of its lattice while the page budget holds, the run stays within its share of
    /// it, and the memory allows it, and a run that does not gets one edge per primitive, which
    /// costs the least and still reads. The bytes charged come back with the edges.
    pub(crate) fn score_edges(
        &mut self,
        governor: &mut Governor,
        budget: &mut PageBudget,
        bits: &BitPage,
        frame: Frame,
        segmented: &lattice::Segmented,
    ) -> Result<(Vec<Scored>, usize), Exceeded> {
        let share = budget
            .edges
            .min(segmented.primitives.len() * LINE_EDGES_PER_PRIMITIVE);
        let mut count = lattice::count_edges(segmented, true);
        let mut rich = true;
        if count > share || count.saturating_mul(EDGE_BYTES) > governor.available() {
            count = lattice::count_edges(segmented, false);
            rich = false;
        }
        let bytes = count.saturating_mul(EDGE_BYTES);
        governor.charge(bytes)?;
        if rich {
            budget.edges -= count;
        }
        let scored = lattice::edges(segmented, rich)
            .into_iter()
            .map(|edge| Scored {
                edge,
                recognition: self
                    .recognizer
                    .recognize(bits, frame, edge.region())
                    .filter(|recognition| {
                        edge.to - edge.from == 1 || covers_ends(segmented, &edge, recognition.ink)
                    }),
                ranked: empty_ranked(),
            })
            .collect();
        Ok((scored, bytes))
    }

    #[cfg(any(test, feature = "build"))]
    /// Recognizes every edge of a whole line at once, or returns nothing for a line with no
    /// primitives or one the page budget cannot cover.
    pub(crate) fn score_line(
        &mut self,
        budget: &mut PageBudget,
        bits: &BitPage,
        frame: Frame,
        line: &Line,
        scale: Scale,
    ) -> Option<(lattice::Segmented, Vec<Scored>)> {
        let segmented = lattice::segment(bits, frame, &line.frame_box, scale);
        let count = segmented.primitives.len();
        if count == 0 || !budget.take_primitives(count) {
            return None;
        }
        let (scored, _) = self
            .score_edges(&mut Governor::unlimited(), budget, bits, frame, &segmented)
            .ok()?;
        Some((segmented, scored))
    }

    /// Reads one line into words with their boxes in the line's frame and the confidence of
    /// each in thousandths, and keeps `governor` charged for what the line holds while it is
    /// read. A line of at most `WINDOW` primitives is decoded whole. A longer line is decoded in
    /// overlapping windows of `WINDOW` primitives whose readings are joined at a character
    /// boundary both of them share in the overlap, so the memory of a line does not grow with
    /// its length. A line the page budget cannot cover is read by shape alone, one primitive at a
    /// time, so every line with ink yields text.
    pub(crate) fn read_line_words(
        &mut self,
        governor: &mut Governor,
        budget: &mut PageBudget,
        sheet: Sheet,
        line: &Line,
        options: ReadOptions,
    ) -> Result<(Vec<(decode::Word, u16)>, usize), Exceeded> {
        let (bits, frame, scale) = (sheet.bits, sheet.frame, sheet.scale);
        let columns = (line.frame_box.x1 - line.frame_box.x0).max(0.0) as usize + 2;
        let charged = columns
            .saturating_mul(COLUMN_BYTES)
            .saturating_add(lattice::segment_bytes(columns))
            .saturating_add(LINE_BYTES);
        governor.charge(charged)?;
        let segmented = lattice::segment(bits, frame, &line.frame_box, scale);
        let count = segmented.primitives.len();
        if count == 0 {
            governor.release(charged);
            return Ok((Vec::new(), 0));
        }
        let kept = count.saturating_mul(LINE_PRIMITIVE_BYTES);
        let held = count.saturating_mul(LINE_WORD_BYTES);
        if let Err(exceeded) = governor.charge(kept.saturating_add(held)) {
            governor.release(charged);
            return Err(exceeded);
        }
        let read = self.read_primitives(governor, budget, sheet, &segmented, options);
        governor.release(charged + kept);
        if read.is_err() {
            governor.release(held);
        }
        read.map(|words| (words, held))
    }

    fn read_primitives(
        &mut self,
        governor: &mut Governor,
        budget: &mut PageBudget,
        sheet: Sheet,
        segmented: &lattice::Segmented,
        options: ReadOptions,
    ) -> Result<Vec<(decode::Word, u16)>, Exceeded> {
        let count = segmented.primitives.len();
        let words = if budget.take_primitives(count) {
            self.read_windows(
                governor,
                budget,
                sheet,
                segmented,
                options,
                (WINDOW, OVERLAP),
            )?
        } else {
            self.read_shapes(governor, sheet, segmented)?
        };
        let weights = self.weights(segmented.height);
        Ok(words
            .into_iter()
            .map(|word| {
                let permille = permille_of(&weights, &word);
                (word, permille)
            })
            .collect())
    }

    fn read_windows(
        &mut self,
        governor: &mut Governor,
        budget: &mut PageBudget,
        sheet: Sheet,
        segmented: &lattice::Segmented,
        options: ReadOptions,
        (window_size, overlap): (usize, usize),
    ) -> Result<Vec<decode::Word>, Exceeded> {
        let count = segmented.primitives.len();
        let mut words = Vec::new();
        let mut previous = None;
        let mut held: Option<(Piece, u32)> = None;
        let mut start = 0;
        loop {
            let end = (start + window_size).min(count);
            let window_bytes = (end - start).saturating_mul(PRIMITIVE_BYTES);
            governor.charge(window_bytes)?;
            let window = lattice::Segmented {
                height: segmented.height,
                primitives: segmented.primitives[start..end].to_vec(),
            };
            let scored = self.score_edges(governor, budget, sheet.bits, sheet.frame, &window);
            let (mut scored, edge_bytes) = match scored {
                Ok(found) => found,
                Err(exceeded) => {
                    governor.release(window_bytes);
                    return Err(exceeded);
                }
            };
            let (reading, spacing) = self.read_scored(&window, &mut scored, options);
            drop(scored);
            self.gaps.shown.add(spacing.words);
            self.gaps.waiting |= spacing.undecided;
            governor.release(window_bytes + edge_bytes);
            governor.spend()?;
            let mut piece = Piece {
                reading: shifted(reading, start as u32),
                spacing,
            };
            if let Some((mut before, before_end)) = held.take() {
                let cut = cut_between(&before, &piece, start as u32, before_end);
                before.reading.retain(|edge| edge.to <= cut);
                piece.reading.retain(|edge| edge.from >= cut);
                self.append(&mut words, &mut previous, &before, options);
            }
            if end == count {
                self.append(&mut words, &mut previous, &piece, options);
                return Ok(words);
            }
            held = Some((piece, end as u32));
            start += window_size - overlap;
        }
    }

    fn append(
        &self,
        words: &mut Vec<decode::Word>,
        previous: &mut Option<Tail>,
        piece: &Piece,
        options: ReadOptions,
    ) {
        let linker = self.linker(piece.spacing, options);
        let templates = self.recognizer.templates();
        decode::append_words(words, previous, &piece.reading, &linker, &|class| {
            templates.char_of(class as usize)
        });
    }

    fn read_shapes(
        &mut self,
        governor: &mut Governor,
        sheet: Sheet,
        segmented: &lattice::Segmented,
    ) -> Result<Vec<decode::Word>, Exceeded> {
        let (bits, frame) = (sheet.bits, sheet.frame);
        governor.charge(SHAPE_CHUNK_BYTES)?;
        let weights = self.weights(segmented.height);
        let linker = Linker {
            bigrams: None,
            kinds: &self.kinds,
            spacing: Spacing::new(
                Some(decode::fallback_gap(segmented.height).max(2)),
                0,
                segmented.height,
            ),
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
            script_weight: self.params.script,
            unseen_weight: self.params.unseen,
        };
        let mut words = Vec::new();
        let mut previous = None;
        let natural = lattice::natural_edges(segmented);
        for edges in natural.chunks(WINDOW) {
            let found: Vec<Option<Recognition>> = edges
                .iter()
                .map(|edge| self.recognizer.recognize(bits, frame, edge.region()))
                .collect();
            let accepted: Vec<Recognition> = found
                .iter()
                .flatten()
                .copied()
                .filter(|recognition| {
                    recognition.len > 0
                        && weights.distance(recognition.shortlist[0].distance) <= GLYPH_REJECT
                })
                .collect();
            let context = self.recognizer.calibrate(&accepted);
            let mut reading = Reading::default();
            for (edge, recognition) in edges.iter().zip(&found) {
                let Some(recognition) = recognition else {
                    continue;
                };
                let ranked = self.recognizer.rank(recognition, context.as_ref());
                let best = ranked.items[0];
                if ranked.len > 0 && weights.distance(best.distance) <= GLYPH_REJECT {
                    reading.chars.push((best.class, *edge));
                    reading.distances.push(best.distance);
                }
            }
            let templates = self.recognizer.templates();
            decode::append_words(&mut words, &mut previous, &reading, &linker, &|class| {
                templates.char_of(class as usize)
            });
            governor.spend()?;
        }
        governor.release(SHAPE_CHUNK_BYTES);
        Ok(words)
    }

    fn linker(&self, spacing: Spacing, options: ReadOptions) -> Linker<'_> {
        Linker {
            bigrams: options.language_model.then_some(&self.bigrams),
            kinds: &self.kinds,
            spacing,
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
            script_weight: self.params.script,
            unseen_weight: self.params.unseen,
        }
    }

    #[cfg(test)]
    /// Reads one line, with or without the language model.
    pub(crate) fn read_line(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        line: &Line,
        scale: Scale,
        budget: &mut PageBudget,
        options: ReadOptions,
    ) -> String {
        let words = self
            .read_line_words(
                &mut Governor::unlimited(),
                budget,
                Sheet { bits, frame, scale },
                line,
                options,
            )
            .map(|(words, _)| words)
            .unwrap_or_default();
        let texts: Vec<String> = words.into_iter().map(|(word, _)| word.text).collect();
        texts.join(" ")
    }

    #[cfg(any(test, feature = "build"))]
    /// Decodes the scored edges of a line.
    pub(crate) fn decode_line(
        &self,
        segmented: &lattice::Segmented,
        scored: &mut [Scored],
        options: ReadOptions,
    ) -> String {
        let (reading, spacing) = self.read_scored(segmented, scored, options);
        let linker = self.linker(spacing, options);
        let templates = self.recognizer.templates();
        decode::text_of(&reading, &linker, &|class| {
            templates.char_of(class as usize)
        })
    }

    fn read_scored(
        &self,
        segmented: &lattice::Segmented,
        scored: &mut [Scored],
        options: ReadOptions,
    ) -> (Reading, Spacing) {
        let weights = self.weights(segmented.height);
        let nodes = segmented.primitives.len();
        let path = decode::first_pass(&weights, &self.kinds, scored, nodes);
        let context = decode::context_of(&self.recognizer, scored, &path);
        for item in scored.iter_mut() {
            item.ranked = item
                .recognition
                .as_ref()
                .map_or_else(empty_ranked, |recognition| {
                    self.recognizer.rank(recognition, context.as_ref())
                });
        }
        let spacing = decode::spacing_of(
            scored,
            &path,
            segmented.height,
            &self.kinds,
            options.script_prior,
            options.page_gap,
        );
        let linker = self.linker(spacing, options);
        let mut reading = decode::beam(&weights, &linker, scored, nodes);
        let templates = self.recognizer.templates();
        decode::settle_grid(&mut reading, segmented.height, &self.kinds, &|class| {
            let twin = script::twin_of(templates.char_of(class as usize))?;
            let class = templates.lower_bound(twin);
            (class < templates.classes && templates.char_of(class) == twin).then_some(class as u32)
        });
        (reading, spacing)
    }

    fn orientation_score(&mut self, bits: &BitPage, layout: &Layout) -> OrientationScore {
        let frame = layout_frame(layout);
        let lines = &layout.lines;
        if lines.is_empty() {
            return OrientationScore::NONE;
        }
        let reject = GLYPH_REJECT;
        let (mut total, mut count, mut confident) = (0i64, 0i64, 0u32);
        for line in longest_lines(lines) {
            let segmented = lattice::segment(bits, frame, &line.frame_box, layout.scale);
            let weights = self.weights(segmented.height);
            let mut taken = 0;
            for edge in lattice::edges(&segmented, false) {
                if taken == ORIENTATION_GLYPHS {
                    break;
                }
                if edge.width() < (segmented.height / 6).max(2) {
                    continue;
                }
                if let Some(recognition) = self.recognizer.recognize(bits, frame, edge.region()) {
                    let cost = weights.distance(recognition.shortlist[0].distance);
                    total += cost.min(2 * reject);
                    confident += u32::from(cost <= ORIENTATION_CONFIDENT_COST);
                    count += 1;
                    taken += 1;
                }
            }
        }
        OrientationScore {
            total,
            count,
            confident,
        }
    }

    /// Decides how many quarter turns the page needs to read upright, by recognizing a few
    /// glyphs of the longest lines in each of the four orientations and keeping the one whose
    /// glyphs match their templates best, where a glyph that an orientation cannot supply, counted
    /// against the orientation that supplies the most on this page, costs as much as noise, so
    /// that sideways lines of single glyphs cannot win on the few they read well, while a short
    /// page is not diluted by slots that no orientation can fill. A page leaves upright only for an orientation that matches better on average, by a margin
    /// per glyph as well as in total, and also has more glyphs that match their templates closely or matches by a wide margin, and
    /// only if its glyphs match clearly better than noise, because a page whose strokes were
    /// broken before it got here matches every orientation about as badly, and an average alone
    /// lets noise win by a small margin. The page is never turned, only the way it is looked up.
    pub(crate) fn choose_orientation(
        &mut self,
        bits: &BitPage,
        split: &Split,
        scale: Scale,
    ) -> (u8, Layout) {
        let upright = pipeline::layout_of(bits, split, scale, 0);
        let upright_score = self.orientation_score(bits, &upright);
        let reject = GLYPH_REJECT as u64;
        if upright_score.cost(upright_score.count) <= reject / 100 * ORIENTATION_SURE_PERCENT {
            return (0, upright);
        }
        let mut turned = Vec::with_capacity(3);
        for quarter in 1..4u8 {
            let layout = pipeline::layout_of(bits, split, scale, quarter);
            let score = self.orientation_score(bits, &layout);
            turned.push((quarter, layout, score));
        }
        let slots = turned
            .iter()
            .map(|held| held.2.count)
            .fold(upright_score.count, i64::max);
        let upright_cost = upright_score.cost(slots);
        let best = turned.into_iter().min_by_key(|held| held.2.cost(slots));
        match best {
            Some((quarter, layout, score))
                if score.cost(slots) < upright_cost / 100 * ORIENTATION_KEEP_PERCENT
                    && score.cost(slots) <= reject / 100 * ORIENTATION_TURNED_PERCENT
                    && (upright_score.count == 0
                        || score.total * upright_score.count * 100
                            < upright_score.total
                                * score.count
                                * ORIENTATION_KEEP_PERCENT as i64)
                    && (score.confident > upright_score.confident
                        || score.cost(slots)
                            < upright_cost / 100 * ORIENTATION_DECISIVE_PERCENT) =>
            {
                (quarter, layout)
            }
            _ => (0, upright),
        }
    }
}

#[derive(Clone, Copy)]
struct OrientationScore {
    total: i64,
    count: i64,
    confident: u32,
}

impl OrientationScore {
    const NONE: Self = Self {
        total: 0,
        count: 0,
        confident: 0,
    };

    fn cost(self, slots: i64) -> u64 {
        if self.count == 0 {
            return u64::MAX;
        }
        let slots = slots.clamp(1, (ORIENTATION_LINES * ORIENTATION_GLYPHS) as i64);
        let missing = (slots - self.count).max(0);
        ((self.total + missing * 2 * GLYPH_REJECT) / slots.max(self.count)) as u64
    }
}

fn longest_lines(lines: &[Line]) -> impl Iterator<Item = &Line> {
    let width = |line: &Line| line.frame_box.x1 - line.frame_box.x0;
    let mut longest: [Option<&Line>; ORIENTATION_LINES] = [None; ORIENTATION_LINES];
    for line in lines {
        let found = longest
            .iter()
            .position(|slot| slot.is_none_or(|held| width(held) < width(line)));
        if let Some(at) = found {
            longest[at..].rotate_right(1);
            longest[at] = Some(line);
        }
    }
    longest.into_iter().flatten()
}

fn line_read(line: &Line, words: &[(decode::Word, u16)]) -> Option<LineRead> {
    let glyphs: u32 = words.iter().map(|(word, _)| word.chars).sum();
    if glyphs == 0 {
        return None;
    }
    let total: u64 = words
        .iter()
        .map(|(word, permille)| u64::from(word.chars) * u64::from(*permille))
        .sum();
    let frame_box = line.frame_box;
    Some(LineRead {
        x: (frame_box.x0 + frame_box.x1) / 2.0,
        y: (frame_box.y0 + frame_box.y1) / 2.0,
        height: frame_box.y1 - frame_box.y0,
        glyphs,
        permille: (total / u64::from(glyphs)) as u32,
    })
}

fn permille_of(weights: &Weights, word: &decode::Word) -> u16 {
    let reject = GLYPH_REJECT;
    let mean = word.distance_sum / u64::from(word.chars.max(1));
    let cost = weights
        .distance(u32::try_from(mean).unwrap_or(u32::MAX))
        .min(reject);
    (1000 - cost * 1000 / reject) as u16
}

fn layout_frame(layout: &Layout) -> Frame {
    Frame::with_quarter(layout.skew.milli_degrees, layout.quarter)
}

fn rule_in_input(rule: &rules::Rule, frame: Frame, scale: Scale) -> text::Rule {
    let (start, end) = (rule.start as f32, rule.end as f32 + 1.0);
    let across = rule.position as f32 + 0.5;
    let ((ax, ay), (bx, by)) = if rule.horizontal {
        ((start, across), (end, across))
    } else {
        ((across, start), (across, end))
    };
    let (ax, ay) = frame.to_image(ax, ay);
    let (bx, by) = frame.to_image(bx, by);
    let (ax, ay) = scale.to_input(ax, ay);
    let (bx, by) = scale.to_input(bx, by);
    text::Rule {
        x0: ax,
        y0: ay,
        x1: bx,
        y1: by,
    }
}

fn line_bytes(line: &text::Line) -> usize {
    line.text.capacity()
        + line.words.capacity() * size_of::<text::Word>()
        + line
            .words
            .iter()
            .map(|word| word.text.capacity())
            .sum::<usize>()
}

fn page_line(
    governor: &mut Governor,
    sheet: Sheet,
    line: &Line,
    words: Vec<(decode::Word, u16)>,
    held: usize,
    min_permille: u16,
) -> Result<Option<text::Line>, Exceeded> {
    let words: Vec<text::Word> = words
        .into_iter()
        .filter(|(_, permille)| *permille >= min_permille)
        .map(|(word, permille)| text::Word {
            text: word.text,
            bounds: lines::to_input_bounds(
                &FloatBox {
                    x0: word.x0 as f32,
                    y0: word.y0 as f32,
                    x1: word.x1 as f32,
                    y1: word.y1 as f32,
                },
                sheet.frame,
                sheet.scale,
            )
            .into(),
            confidence: f32::from(permille) / 1000.0,
        })
        .collect();
    if words.is_empty() {
        governor.release(held);
        return Ok(None);
    }
    let joined = words.iter().map(|word| word.text.len() + 1).sum::<usize>();
    let planned =
        joined.saturating_add(words.len() * (size_of::<&str>() + size_of::<text::Word>()));
    governor.charge(planned)?;
    let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
    let built = text::Line {
        text: texts.join(" "),
        bounds: line.bounds.into(),
        words,
    };
    let actual = line_bytes(&built);
    governor.release(held);
    if actual > planned {
        governor.charge(actual - planned)?;
    } else {
        governor.release(planned - actual);
    }
    Ok(Some(built))
}

/// Reads the packed page and returns its text. `governor` is charged for the stages as they run
/// and fails the read when a limit is passed. The bytes charged at the start are the ones the
/// page and the engine already hold.
pub(crate) fn read_bits_with(
    engine: &mut Engine,
    bits: &BitPage,
    scale: Scale,
    options: ReadOptions,
    governor: &mut Governor,
) -> Result<Text, ReadError> {
    let mut budget = PageBudget::new();
    governor.spend()?;
    let sweep = scale.width.saturating_mul(SWEEP_COLUMN_BYTES);
    governor.charge(sweep)?;
    let affordable = governor.available() / COMPONENT_BYTES;
    if affordable == 0 && options.max_components > 0 {
        return Err(ReadError::Limit(Exceeded::Memory));
    }
    let limit = options.max_components.min(affordable);
    let phase = limit * COMPONENT_BYTES;
    governor.charge(phase)?;
    let split = pipeline::find_components_within(bits, scale, limit);
    governor.release(sweep);
    governor.spend()?;
    let layout = if options.orientation {
        engine.choose_orientation(bits, &split, scale).1
    } else {
        pipeline::layout_of(bits, &split, scale, 0)
    };
    governor.spend()?;
    let frame = layout_frame(&layout);
    let found = if layout.quarter == 0 {
        layout.rules.clone()
    } else {
        rules::find_rules(
            bits,
            &split.text,
            &split.line_art,
            Frame::new(layout.skew.milli_degrees),
            scale,
        )
    };
    drop(split);
    governor.spend()?;
    governor.release(phase);
    let kept = layout.lines.len() * size_of::<Line>()
        + found.len() * size_of::<rules::Rule>()
        + layout.lines.len() * size_of::<text::Line>()
        + layout.lines.len() * (size_of::<LineRead>() + size_of::<usize>())
        + found.len() * size_of::<text::Rule>();
    governor.charge(kept)?;
    let upright = Frame::new(layout.skew.milli_degrees);
    let sheet = Sheet { bits, frame, scale };
    let mut lines: Vec<text::Line> = Vec::with_capacity(layout.lines.len());
    let mut options = options;
    let mut shown = Tally::default();
    let mut reads: Vec<LineRead> = Vec::with_capacity(layout.lines.len());
    let mut owners: Vec<usize> = Vec::with_capacity(layout.lines.len());
    let mut waiting: Vec<(usize, &Line)> = Vec::new();
    engine.gaps = PageGaps::default();
    for line in &layout.lines {
        engine.gaps.waiting = false;
        let (words, held) = engine.read_line_words(governor, &mut budget, sheet, line, options)?;
        governor.spend()?;
        if let Some(read) = line_read(line, &words) {
            reads.push(read);
        }
        for (word, permille) in &words {
            shown.add(&word.text, u32::from(*permille));
        }
        options.script_prior = shown.prior(PAGE_SCRIPT_MASS);
        options.page_gap = engine.gaps.shown.mean();
        let undecided = engine.gaps.waiting;
        let Some(built) = page_line(governor, sheet, line, words, held, options.min_permille)?
        else {
            continue;
        };
        owners.push(reads.len() - 1);
        if undecided {
            waiting.push((lines.len(), line));
        }
        lines.push(built);
    }
    if options.page_gap > 0 {
        for (at, line) in waiting {
            let (words, held) =
                engine.read_line_words(governor, &mut budget, sheet, line, options)?;
            governor.spend()?;
            if let Some(read) = line_read(line, &words) {
                reads[owners[at]] = read;
            }
            let rebuilt = page_line(governor, sheet, line, words, held, options.min_permille)?;
            if let Some(built) = rebuilt {
                governor.release(line_bytes(&lines[at]));
                lines[at] = built;
            }
        }
    }
    let textures = texture::texture_lines(&reads);
    let mut owners = owners.into_iter();
    lines.retain(|line| {
        let owner = owners.next().unwrap_or_default();
        let keep = !textures.get(owner).copied().unwrap_or(false);
        if !keep {
            governor.release(line_bytes(line));
        }
        keep
    });
    let rules = found
        .iter()
        .map(|rule| rule_in_input(rule, upright, scale))
        .collect();
    Ok(Text {
        lines,
        rules,
        rotation: u16::from(layout.quarter) * 90,
        skew: layout.skew.degrees(),
    })
}

#[cfg(test)]
/// Reads a page whose rows are handed over one at a time and returns its text.
pub(crate) fn read_page_with<'a>(
    engine: &mut Engine,
    spec: PageSpec,
    rows: impl IntoIterator<Item = &'a [u8]>,
    options: ReadOptions,
) -> Result<Text, ReadError> {
    let (bits, scale) = pipeline::binarize(spec, rows)?;
    read_bits_with(engine, &bits, scale, options, &mut Governor::unlimited())
}

#[cfg(test)]
/// Reads a page whose rows are handed over one at a time and returns its text.
pub(crate) fn read_page<'a>(
    rows: impl IntoIterator<Item = &'a [u8]>,
    width: usize,
    height: usize,
    dpi: u32,
) -> Result<Text, ReadError> {
    let mut engine = Engine::new()?;
    let spec = PageSpec { width, height, dpi };
    read_page_with(&mut engine, spec, rows, ReadOptions::default())
}

#[cfg(test)]
#[path = "reader.test.rs"]
mod tests;
