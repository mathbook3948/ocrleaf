use crate::bigram_file::BigramError;
use crate::bigram_file::Bigrams;
use crate::bitmap::BitPage;
use crate::decode;
use crate::decode::Linker;
use crate::decode::Reading;
use crate::decode::Scored;
use crate::decode::Weights;
use crate::error::StageError;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lattice;
use crate::lattice::Edge;
use crate::lines::Line;
use crate::pipeline;
use crate::pipeline::Layout;
use crate::recognizer::Candidate;
use crate::recognizer::OUTPUT;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::rules::Split;
use crate::shapes::FloatBox;
use crate::template_file::TemplateError;
use crate::trig::Frame;

const EMBEDDED: &[u8] = include_bytes!("../data/bigram.bin");
const MAX_PAGE_EDGES: usize = 40_000;
const MAX_PAGE_PRIMITIVES: usize = 4 * MAX_PAGE_EDGES;
const LINE_EDGES_PER_PRIMITIVE: usize = 4;
const WINDOW: usize = 512;
const OVERLAP: usize = 64;
const ORIENTATION_LINES: usize = 6;
const ORIENTATION_GLYPHS: usize = 5;
const ORIENTATION_KEEP_PERCENT: u64 = 90;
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
}

impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            language_model: true,
            orientation: true,
        }
    }
}

/// One line of text and the box that holds it in input pixels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReadLine {
    pub(crate) text: String,
    pub(crate) bounds: FloatBox,
}

/// The recognizer and the language model, with the work areas allocated once.
#[derive(Debug)]
pub(crate) struct Reader<'a> {
    pub(crate) recognizer: Recognizer<'a>,
    pub(crate) bigrams: Bigrams<'a>,
    pub(crate) params: crate::bigram_file::DecodeParams,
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

struct Piece {
    chars: Vec<(u32, Edge)>,
    word_gap: Option<i32>,
}

fn shifted(reading: Reading, offset: u32) -> Vec<(u32, Edge)> {
    let mut chars = reading.chars;
    for (_, edge) in &mut chars {
        edge.from += offset;
        edge.to += offset;
    }
    chars
}

fn cut_between(held: &Piece, next: &Piece, from: u32, to: u32) -> u32 {
    let middle = (from + to) / 2;
    let starts: Vec<u32> = next.chars.iter().map(|(_, edge)| edge.from).collect();
    held.chars
        .iter()
        .map(|(_, edge)| edge.to)
        .filter(|&node| node > from && node < to && starts.binary_search(&node).is_ok())
        .min_by_key(|&node| (node.abs_diff(middle), node))
        .unwrap_or(middle)
}

fn empty_ranked() -> Ranked {
    Ranked {
        items: [Candidate::default(); OUTPUT],
        len: 0,
    }
}

impl Reader<'static> {
    /// A reader over the templates and the bigram table built into the crate.
    pub(crate) fn new() -> Result<Self, ReadError> {
        let recognizer = Recognizer::new().map_err(ReadError::Templates)?;
        Self::with_bigrams(recognizer, EMBEDDED)
    }
}

impl<'a> Reader<'a> {
    pub(crate) fn with_bigrams(
        recognizer: Recognizer<'a>,
        bigrams: &'a [u8],
    ) -> Result<Self, ReadError> {
        let bigrams =
            Bigrams::parse(bigrams, recognizer.templates().chars()).map_err(ReadError::Bigrams)?;
        Ok(Self {
            params: bigrams.params,
            bigrams,
            recognizer,
        })
    }

    fn weights(&self, height: i32) -> Weights {
        Weights {
            params: self.params,
            unit_x256: self.recognizer.templates().unit_x256,
            height,
        }
    }

    /// Recognizes the edges of a run of primitives. The run gets every edge of its lattice while
    /// the page budget holds and the run stays within its share of it, and a run that does not
    /// gets one edge per primitive, which costs the least and still reads.
    pub(crate) fn score_edges(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        segmented: &lattice::Segmented,
        budget: &mut PageBudget,
    ) -> Vec<Scored> {
        let share = budget
            .edges
            .min(segmented.primitives.len() * LINE_EDGES_PER_PRIMITIVE);
        let mut edges = lattice::edges(segmented, true);
        if edges.len() > share {
            edges = lattice::edges(segmented, false);
        } else {
            budget.edges -= edges.len();
        }
        edges
            .into_iter()
            .map(|edge| Scored {
                edge,
                recognition: self.recognizer.recognize(bits, frame, edge.region()),
                ranked: empty_ranked(),
            })
            .collect()
    }

    /// Recognizes every edge of a whole line at once, or returns nothing for a line with no
    /// primitives or one the page budget cannot cover.
    pub(crate) fn score_line(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        line: &Line,
        scale: Scale,
        budget: &mut PageBudget,
    ) -> Option<(lattice::Segmented, Vec<Scored>)> {
        let segmented = lattice::segment(bits, frame, &line.frame_box, scale);
        let count = segmented.primitives.len();
        if count == 0 || !budget.take_primitives(count) {
            return None;
        }
        let scored = self.score_edges(bits, frame, &segmented, budget);
        Some((segmented, scored))
    }

    /// Reads one line, with or without the language model. A line of at most `WINDOW` primitives
    /// is decoded whole. A longer line is decoded in overlapping windows of `WINDOW` primitives
    /// whose readings are joined at a character boundary both of them share in the overlap, so
    /// the memory of a line does not grow with its length. A line the page budget cannot cover
    /// is read by shape alone, one primitive at a time, so every line with ink yields text.
    pub(crate) fn read_line(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        line: &Line,
        scale: Scale,
        budget: &mut PageBudget,
        options: ReadOptions,
    ) -> String {
        let segmented = lattice::segment(bits, frame, &line.frame_box, scale);
        let count = segmented.primitives.len();
        if count == 0 {
            return String::new();
        }
        if !budget.take_primitives(count) {
            return self.read_shapes(bits, frame, &segmented);
        }
        if count <= WINDOW {
            let mut scored = self.score_edges(bits, frame, &segmented, budget);
            return self.decode_line(&segmented, &mut scored, options);
        }
        self.read_windows(bits, frame, &segmented, budget, options, (WINDOW, OVERLAP))
    }

    fn read_windows(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        segmented: &lattice::Segmented,
        budget: &mut PageBudget,
        options: ReadOptions,
        (window_size, overlap): (usize, usize),
    ) -> String {
        let count = segmented.primitives.len();
        let mut out = String::new();
        let mut previous = None;
        let mut held: Option<(Piece, u32)> = None;
        let mut start = 0;
        loop {
            let end = (start + window_size).min(count);
            let window = lattice::Segmented {
                height: segmented.height,
                primitives: segmented.primitives[start..end].to_vec(),
            };
            let mut scored = self.score_edges(bits, frame, &window, budget);
            let (reading, word_gap) = self.read_scored(&window, &mut scored, options);
            drop(scored);
            let mut piece = Piece {
                chars: shifted(reading, start as u32),
                word_gap,
            };
            if let Some((mut before, before_end)) = held.take() {
                let cut = cut_between(&before, &piece, start as u32, before_end);
                before.chars.retain(|(_, edge)| edge.to <= cut);
                piece.chars.retain(|(_, edge)| edge.from >= cut);
                previous = self.append(&mut out, previous, &before, options);
            }
            if end == count {
                self.append(&mut out, previous, &piece, options);
                return out;
            }
            held = Some((piece, end as u32));
            start += window_size - overlap;
        }
    }

    fn append(
        &self,
        out: &mut String,
        previous: Option<(u32, i32)>,
        piece: &Piece,
        options: ReadOptions,
    ) -> Option<(u32, i32)> {
        let linker = self.linker(piece.word_gap, options);
        let templates = self.recognizer.templates();
        decode::append_text(out, previous, &piece.chars, &linker, &|class| {
            templates.char_of(class as usize)
        })
    }

    fn read_shapes(
        &mut self,
        bits: &BitPage,
        frame: Frame,
        segmented: &lattice::Segmented,
    ) -> String {
        let weights = self.weights(segmented.height);
        let gap = decode::fallback_gap(segmented.height).max(2);
        let mut out = String::new();
        let mut last_x1: Option<i32> = None;
        for (chunk, primitives) in segmented.primitives.chunks(WINDOW).enumerate() {
            let edges: Vec<Edge> = primitives
                .iter()
                .enumerate()
                .map(|(index, primitive)| {
                    lattice::primitive_edge(chunk * WINDOW + index, primitive)
                })
                .collect();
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
                        && weights.distance(recognition.shortlist[0].distance) <= weights.reject()
                })
                .collect();
            let context = self.recognizer.calibrate(&accepted);
            for (edge, recognition) in edges.iter().zip(&found) {
                let Some(recognition) = recognition else {
                    continue;
                };
                let ranked = self.recognizer.rank(recognition, context.as_ref());
                if ranked.len == 0 || weights.distance(ranked.items[0].distance) > weights.reject()
                {
                    continue;
                }
                if last_x1.is_some_and(|x1| edge.x0 - x1 >= gap) {
                    out.push(' ');
                }
                let class = ranked.items[0].class;
                out.push(self.recognizer.templates().char_of(class as usize));
                last_x1 = Some(edge.x1);
            }
        }
        out
    }

    fn linker(&self, word_gap: Option<i32>, options: ReadOptions) -> Linker<'_> {
        Linker {
            bigrams: options.language_model.then_some(&self.bigrams),
            word_gap,
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
        }
    }

    /// Decodes the scored edges of a line.
    pub(crate) fn decode_line(
        &self,
        segmented: &lattice::Segmented,
        scored: &mut [Scored],
        options: ReadOptions,
    ) -> String {
        let (reading, word_gap) = self.read_scored(segmented, scored, options);
        let linker = self.linker(word_gap, options);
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
    ) -> (Reading, Option<i32>) {
        let weights = self.weights(segmented.height);
        let nodes = segmented.primitives.len();
        let path = decode::first_pass(&weights, scored, nodes);
        let context = decode::context_of(&self.recognizer, scored, &path);
        for item in scored.iter_mut() {
            item.ranked = item
                .recognition
                .as_ref()
                .map_or_else(empty_ranked, |recognition| {
                    self.recognizer.rank(recognition, context.as_ref())
                });
        }
        let word_gap = decode::word_gap(scored, &path, segmented.height);
        let linker = self.linker(word_gap, options);
        (decode::beam(&weights, &linker, scored, nodes), word_gap)
    }

    fn orientation_score(&mut self, bits: &BitPage, layout: &Layout) -> u64 {
        let frame = layout_frame(layout);
        let lines = &layout.lines;
        if lines.is_empty() {
            return u64::MAX;
        }
        let stride = lines.len().div_ceil(ORIENTATION_LINES);
        let reject = i64::from(self.params.reject);
        let (mut total, mut count) = (0i64, 0i64);
        for line in lines.iter().step_by(stride) {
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
                    count += 1;
                    taken += 1;
                }
            }
        }
        if count == 0 {
            return u64::MAX;
        }
        (total / count) as u64
    }

    /// Decides how many quarter turns the page needs to read upright, by recognizing a few
    /// glyphs of a few lines in each of the four orientations and keeping the one whose glyphs
    /// match their templates best. The page is never turned, only the way it is looked up.
    pub(crate) fn choose_orientation(
        &mut self,
        bits: &BitPage,
        split: &Split,
        scale: Scale,
    ) -> (u8, Layout) {
        let upright = pipeline::layout_of(bits, split, scale, 0);
        let upright_score = self.orientation_score(bits, &upright);
        let reject = u64::from(self.params.reject);
        if upright_score <= reject / 100 * ORIENTATION_SURE_PERCENT {
            return (0, upright);
        }
        let mut best = (0u8, upright, upright_score);
        for quarter in 1..4u8 {
            let layout = pipeline::layout_of(bits, split, scale, quarter);
            let score = self.orientation_score(bits, &layout);
            let current = best.2;
            let needed = if best.0 == 0 {
                current / 100 * ORIENTATION_KEEP_PERCENT
            } else {
                current
            };
            if score < needed {
                best = (quarter, layout, score);
            }
        }
        (best.0, best.1)
    }
}

fn layout_frame(layout: &Layout) -> Frame {
    Frame::with_quarter(layout.skew.milli_degrees, layout.quarter)
}

/// Reads a page whose rows are handed over one at a time and returns its lines in reading order.
pub(crate) fn read_page_with<'a>(
    reader: &mut Reader,
    spec: PageSpec,
    rows: impl IntoIterator<Item = &'a [u8]>,
    options: ReadOptions,
) -> Result<Vec<ReadLine>, ReadError> {
    let (bits, scale) = pipeline::binarize(spec, rows)?;
    let split = pipeline::find_components(&bits, scale);
    let layout = if options.orientation {
        reader.choose_orientation(&bits, &split, scale).1
    } else {
        pipeline::layout_of(&bits, &split, scale, 0)
    };
    drop(split);
    let frame = layout_frame(&layout);
    let mut budget = PageBudget::new();
    let mut lines = Vec::with_capacity(layout.lines.len());
    for line in &layout.lines {
        lines.push(ReadLine {
            text: reader.read_line(&bits, frame, line, scale, &mut budget, options),
            bounds: line.bounds,
        });
    }
    Ok(lines)
}

/// Reads a page whose rows are handed over one at a time and returns its lines in reading order.
pub(crate) fn read_page<'a>(
    rows: impl IntoIterator<Item = &'a [u8]>,
    width: usize,
    height: usize,
    dpi: u32,
) -> Result<Vec<ReadLine>, ReadError> {
    let mut reader = Reader::new()?;
    let spec = PageSpec { width, height, dpi };
    read_page_with(&mut reader, spec, rows, ReadOptions::default())
}

#[cfg(test)]
#[path = "reader.test.rs"]
mod tests;
