use std::panic;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;
use std::thread;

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
use crate::decode::Weights;
use crate::decode::digits::DigitWidths;
use crate::decode::digits::digit_widths;
use crate::decode::spacing::PageSpacing;
use crate::decode::spacing::Spacing;
use crate::decode::spacing::Tail;
use crate::decode::spacing::WordGaps;
use crate::decode::spacing::fallback_gap;
use crate::decode::spacing::settle_grid;
use crate::decode::spacing::spacing_of;
use crate::decode::spacing::syllable_cell;
use crate::decode::spacing::system_costs;
use crate::error::StageError;
#[cfg(test)]
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lattice;
use crate::lines::Line;
use crate::pipeline::Layout;
use crate::recognizer::Buffers;
use crate::recognizer::Candidate;
use crate::recognizer::InkBox;
use crate::recognizer::LineContext;
use crate::recognizer::Matcher;
use crate::recognizer::OUTPUT;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::recognizer::Style;
use crate::script;
use crate::script::KINDS;
use crate::script::Kind;
use crate::script::sets_marks_in_the_middle;
use crate::shapes::FloatBox;
use crate::template_file::BEARING_LEN;
use crate::template_file::Bearings;
use crate::template_file::STYLE_SLOTS;
use crate::template_file::SYSTEMS;
use crate::template_file::TemplateError;
use crate::trig::Frame;
use crate::work;

mod orientation;
pub(crate) mod page;

const EMBEDDED: &[u8] = include_bytes!("../data/bigram.bin");
pub(crate) const MAX_PAGE_EDGES: usize = 40_000;
const MAX_PAGE_PRIMITIVES: usize = 4 * MAX_PAGE_EDGES;
const LINE_EDGES_PER_PRIMITIVE: usize = 4;
pub(crate) const WINDOW: usize = 512;
const OVERLAP: usize = 64;
const GLYPH_REJECT: i64 = 7000;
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
    /// How many Han characters of each writing system the page has shown before the line.
    pub(crate) systems_seen: [u32; SYSTEMS],
    pub(crate) page_gap: i32,
    /// The mean digit pitch the page has shown, in thousandths of a line height.
    pub(crate) page_pitch: i32,
    /// The mean pitch of the syllables the page has shown, in thousandths of a line height.
    pub(crate) page_syllable_pitch: i32,
    /// How wide the page has drawn its digits.
    pub(crate) page_digits: DigitWidths,
    /// The class the line above ended with, when the line may go on with its last word.
    pub(crate) above: Option<u32>,
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            language_model: true,
            orientation: true,
            min_permille: 0,
            max_components: MAX_COMPONENTS,
            script_prior: [0; KINDS],
            systems_seen: [0; SYSTEMS],
            page_gap: 0,
            page_pitch: 0,
            page_syllable_pitch: 0,
            page_digits: DigitWidths::default(),
            above: None,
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
    typical: Option<[i32; BEARING_LEN]>,
    pub(crate) params: crate::bigram_file::DecodeParams,
    gaps: PageGaps,
    /// The most threads that recognize the glyphs of a line at one time.
    pub(crate) threads: usize,
}

#[derive(Clone, Copy, Debug, Default)]
struct PageGaps {
    shown: WordGaps,
    pitches: WordGaps,
    syllables: WordGaps,
    digits: DigitWidths,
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
        farther_dash: 0,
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
        static PARSED: OnceLock<Result<Bigrams<'static>, BigramError>> = OnceLock::new();
        let recognizer = Recognizer::new().map_err(ReadError::Templates)?;
        let chars = recognizer.templates().chars();
        let bigrams = PARSED.get_or_init(|| Bigrams::parse(EMBEDDED, chars));
        Ok(Self::over(recognizer, bigrams.map_err(ReadError::Bigrams)?))
    }
}

impl<'a> Engine<'a> {
    /// The heap bytes an engine over `classes` template classes holds: the recognizer and the
    /// script of each class. The bigram table is read in place and holds nothing.
    pub(crate) const fn heap_bytes(classes: usize) -> usize {
        Recognizer::heap_bytes(classes) + classes * size_of::<Kind>()
    }

    #[cfg(any(test, feature = "build"))]
    pub(crate) fn with_bigrams(
        recognizer: Recognizer<'a>,
        bigrams: &'a [u8],
    ) -> Result<Self, ReadError> {
        let bigrams =
            Bigrams::parse(bigrams, recognizer.templates().chars()).map_err(ReadError::Bigrams)?;
        Ok(Self::over(recognizer, bigrams))
    }

    fn over(recognizer: Recognizer<'a>, bigrams: Bigrams<'a>) -> Self {
        let templates = recognizer.templates();
        let listed = templates.chars().chars().map(script::kind_of);
        let unlisted = std::iter::repeat(script::kind_of(char::REPLACEMENT_CHARACTER));
        let kinds = listed.chain(unlisted).take(templates.classes).collect();
        let typical = typical_bearing(templates.chars(), templates.bearings());
        Self {
            typical,
            params: bigrams.params,
            bigrams,
            kinds,
            recognizer,
            gaps: PageGaps::default(),
            threads: 1,
        }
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
        let natural = lattice::natural_edges(segmented);
        let is_natural = |edge: &lattice::Edge| {
            natural
                .binary_search_by_key(&(edge.from, edge.to), |held| (held.from, held.to))
                .is_ok()
        };
        let mut scored: Vec<Scored> = lattice::edges(segmented, rich)
            .into_iter()
            .map(|edge| Scored {
                edge,
                recognition: None,
                ranked: empty_ranked(),
            })
            .collect();
        let gains = Mutex::new([StyleGain::default(); STYLE_SLOTS]);
        self.on_every(governor, &mut scored, |matcher, buffers, held| {
            if !is_natural(&held.edge) {
                return;
            }
            let merged = Style::Merged;
            held.recognition = matcher.recognize(buffers, merged, bits, frame, held.edge.region());
            let styles = held
                .recognition
                .as_ref()
                .and_then(|recognition| matcher.styles(buffers, recognition));
            let (Some((distances, count)), Ok(mut gains)) = (styles, gains.lock()) else {
                return;
            };
            for (slot, gain) in gains.iter_mut().enumerate().take(count) {
                gain.add(distances[0], distances[slot]);
            }
        });
        let gains = gains.into_inner().unwrap_or_else(PoisonError::into_inner);
        let style = (1..STYLE_SLOTS)
            .filter(|&slot| gains[slot].agrees())
            .max_by_key(|&slot| gains[slot].sum)
            .map_or(Style::Merged, |slot| Style::Of(slot as u8 - 1));
        self.on_every(governor, &mut scored, |matcher, buffers, held| {
            let edge = held.edge;
            if style != Style::Merged || !is_natural(&edge) {
                held.recognition = matcher.recognize(buffers, style, bits, frame, edge.region());
            }
            held.recognition = held.recognition.filter(|recognition| {
                edge.to - edge.from == 1 || covers_ends(segmented, &edge, recognition.ink)
            });
        });
        Ok((scored, bytes))
    }

    fn on_every<Item: Send>(
        &mut self,
        governor: &mut Governor,
        items: &mut [Item],
        read: impl Fn(&Matcher<'a>, &mut Buffers, &mut Item) + Sync,
    ) {
        let (matcher, own) = self.recognizer.parts();
        let wanted = self.threads.min(items.len()).saturating_sub(1);
        let helpers = wanted.min(governor.available() / size_of::<Buffers>());
        let bytes = helpers * size_of::<Buffers>();
        let charged = governor.charge(bytes).is_ok();
        let helpers = if charged { helpers } else { 0 };
        let queue = Mutex::new(items.iter_mut());
        let take = || queue.lock().ok().and_then(|mut items| items.next());
        let run = |buffers: &mut Buffers| {
            while let Some(item) = take() {
                read(matcher, buffers, item);
            }
        };
        thread::scope(|scope| {
            let help = || {
                run(&mut Buffers::boxed());
                work::take()
            };
            let helpers: Vec<_> = (0..helpers)
                .filter_map(|_| thread::Builder::new().spawn_scoped(scope, help).ok())
                .collect();
            run(own);
            for helper in helpers {
                match helper.join() {
                    Ok(units) => work::add(units),
                    Err(panic) => panic::resume_unwind(panic),
                }
            }
        });
        if charged {
            governor.release(bytes);
        }
    }

    #[cfg(test)]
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
            let doubtful = self.take_digits(&reading, &scored, &options);
            drop(scored);
            self.gaps.shown.add(spacing.words);
            self.gaps.pitches.add(spacing.pitches);
            self.gaps.syllables.add(spacing.syllables);
            self.gaps.waiting |= spacing.undecided || doubtful;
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

    fn take_digits(&mut self, reading: &Reading, scored: &[Scored], options: &ReadOptions) -> bool {
        let numerals = self.recognizer.numerals();
        let classes = (&numerals, self.recognizer.underscore());
        let known = &options.page_digits;
        let (shown, doubtful) = digit_widths(reading, scored, &self.kinds, classes, known);
        self.gaps.digits.add(&shown);
        doubtful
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
            reaches: self.recognizer.templates().reaches(),
            bearings: self.recognizer.templates().bearings(),
            typical: self.typical,
            systems: self.recognizer.templates().systems(),
            spacing: Spacing::new(
                Some(fallback_gap(segmented.height).max(2)),
                0,
                segmented.height,
            ),
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
            script_weight: self.params.script,
            unseen_weight: self.params.unseen,
            relief: 0,
            apart: self.recognizer.apart(),
            rare: self.recognizer.rare_prior(),
            dashes: self.recognizer.dashes(),
            asterisk: self.recognizer.asterisk(),
            underscore: self.recognizer.underscore(),
            numerals: self.recognizer.numerals(),
            digits: DigitWidths::default(),
            above: None,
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
                let judged = self
                    .recognizer
                    .confidence_distance(recognition, best.class, context.as_ref())
                    .unwrap_or(best.distance);
                if ranked.len > 0 && weights.distance(judged) <= GLYPH_REJECT {
                    reading.chars.push((best.class, *edge));
                    reading.distances.push(judged);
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

    /// The class a line may go on from: the last one of the line that ended just above it, when
    /// that class is of a script that breaks a word between two lines.
    pub(crate) fn above(&self, ended: Option<(FloatBox, u32)>, line: &FloatBox) -> Option<u32> {
        let (above, last) = ended?;
        let beneath = line.y0 >= above.y1 && line.y0 - above.y1 < above.height();
        let under = beneath && line.x0 < above.x1 && above.x0 < line.x1;
        let wraps = matches!(
            self.kinds.get(last as usize),
            Some(Kind::Hangul | Kind::Ideographic)
        );
        (under && wraps).then_some(last)
    }

    fn linker(&self, spacing: Spacing, options: ReadOptions) -> Linker<'_> {
        Linker {
            bigrams: options.language_model.then_some(&self.bigrams),
            kinds: &self.kinds,
            reaches: self.recognizer.templates().reaches(),
            bearings: self.recognizer.templates().bearings(),
            typical: self.typical,
            systems: self.recognizer.templates().systems(),
            spacing,
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
            script_weight: self.params.script,
            unseen_weight: self.params.unseen,
            relief: 0,
            apart: self.recognizer.apart(),
            rare: self.recognizer.rare_prior(),
            dashes: self.recognizer.dashes(),
            asterisk: self.recognizer.asterisk(),
            underscore: self.recognizer.underscore(),
            numerals: self.recognizer.numerals(),
            digits: options.page_digits,
            above: options.above,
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

    #[cfg(test)]
    /// Decodes the scored edges of a line.
    pub(crate) fn decode_line(
        &mut self,
        segmented: &lattice::Segmented,
        scored: &mut [Scored],
        options: ReadOptions,
    ) -> String {
        let (reading, spacing) = self.read_scored(segmented, scored, options);
        self.take_digits(&reading, scored, &options);
        let linker = self.linker(spacing, options);
        let templates = self.recognizer.templates();
        decode::text_of(&reading, &linker, &|class| {
            templates.char_of(class as usize)
        })
    }

    fn rank_all(&self, scored: &mut [Scored], context: Option<&LineContext>) {
        for item in scored.iter_mut() {
            item.ranked = item
                .recognition
                .as_ref()
                .map_or_else(empty_ranked, |recognition| {
                    self.recognizer.rank(recognition, context)
                });
        }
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
        let mut spacing = spacing_of(
            scored,
            &path,
            segmented.height,
            &self.kinds,
            self.recognizer.templates().bearings(),
            options.script_prior,
            PageSpacing {
                word_gap: options.page_gap,
                syllable_pitch: options.page_syllable_pitch,
            },
        );
        spacing.system = system_costs(options.systems_seen);
        spacing.take_page_pitch(options.page_pitch);
        let templates = self.recognizer.templates();
        spacing.cell = syllable_cell(scored, &path, &self.kinds, spacing.height, &|class| {
            let shape = templates.shape(class as usize);
            (i32::from(shape.width), i32::from(shape.height))
        });
        let linker = Linker {
            relief: if options.language_model {
                decode::relief_of(&weights, scored, &path)
            } else {
                0
            },
            ..self.linker(spacing, options)
        };
        let middle = sets_marks_in_the_middle(options.script_prior, options.systems_seen);
        let mut contexts = decode::contexts_of(&self.recognizer, scored, &path, middle);
        for context in &mut contexts {
            context.set_in_cells = spacing.is_set_in_cells();
        }
        let mut tried: Vec<Option<LineContext>> = contexts.iter().copied().map(Some).collect();
        if tried.is_empty() {
            tried.push(None);
        }
        let mut best: Option<(i64, usize, Reading)> = None;
        for (at, context) in tried.iter().enumerate() {
            self.rank_all(scored, context.as_ref());
            let (reading, cost) = decode::beam_with_cost(&weights, &linker, scored, nodes);
            if best.as_ref().is_none_or(|(held, _, _)| cost < *held) {
                best = Some((cost, at, reading));
            }
        }
        let (_, chosen, mut reading) = best.unwrap_or_default();
        let context = tried[chosen];
        if chosen + 1 != tried.len() {
            self.rank_all(scored, context.as_ref());
        }
        for ((&(class, _), distance), &at) in reading
            .chars
            .iter()
            .zip(&mut reading.distances)
            .zip(&reading.scored_at)
        {
            let judged = scored[at as usize]
                .recognition
                .as_ref()
                .and_then(|recognition| {
                    self.recognizer
                        .confidence_distance(recognition, class, context.as_ref())
                });
            if let Some(judged) = judged {
                *distance = judged;
            }
        }
        let templates = self.recognizer.templates();
        let page = options.script_prior;
        settle_grid(
            &mut reading,
            segmented.height,
            &self.kinds,
            page,
            &|class| {
                let twin = script::twin_of(templates.char_of(class as usize))?;
                let class = templates.lower_bound(twin);
                (class < templates.classes && templates.char_of(class) == twin)
                    .then_some(class as u32)
            },
        );
        (reading, spacing)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct StyleGain {
    sum: i128,
    squares: u128,
}

impl StyleGain {
    fn add(&mut self, merged: u32, styled: u32) {
        let gain = i128::from(merged) - i128::from(styled);
        self.sum += gain;
        self.squares += gain.unsigned_abs().pow(2);
    }

    fn agrees(&self) -> bool {
        self.sum > 0 && self.sum.unsigned_abs().pow(2) > self.squares
    }
}

fn typical_bearing(chars: &str, bearings: Bearings) -> Option<[i32; BEARING_LEN]> {
    let mut sums = [0i32; BEARING_LEN];
    let mut letters = 0;
    for (class, c) in chars.chars().take(bearings.classes()).enumerate() {
        if c.is_ascii_lowercase() {
            letters += 1;
            for (side, sum) in sums.iter_mut().enumerate() {
                *sum += bearings.of(class, side);
            }
        }
    }
    (letters > 0).then(|| sums.map(|sum| sum / letters))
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

#[cfg(test)]
#[path = "reader.test.rs"]
mod tests;
