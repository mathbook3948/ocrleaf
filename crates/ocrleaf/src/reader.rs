use crate::bigram_file::BigramError;
use crate::bigram_file::Bigrams;
use crate::bitmap::BitPage;
use crate::decode;
use crate::decode::Linker;
use crate::decode::Scored;
use crate::decode::Weights;
use crate::error::StageError;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lattice;
use crate::lines::Line;
use crate::pipeline;
use crate::pipeline::Layout;
use crate::recognizer::Candidate;
use crate::recognizer::OUTPUT;
use crate::recognizer::Ranked;
use crate::recognizer::Recognizer;
use crate::rules::Split;
use crate::shapes::FloatBox;
use crate::template_file::TemplateError;
use crate::trig::Frame;

const EMBEDDED: &[u8] = include_bytes!("../data/bigram.bin");
const MAX_PAGE_EDGES: usize = 40_000;
const MAX_PAGE_PRIMITIVES: usize = 4 * MAX_PAGE_EDGES;
const LINE_EDGES_PER_PRIMITIVE: usize = 4;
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

/// What one page may still spend. Every page starts with a new one, so what a page reads never
/// depends on the pages read before it.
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

    /// Recognizes the edges of a line. A line gets every edge of its lattice while the page
    /// budget holds and the line stays within its share of it, and a line that does not gets
    /// one edge per primitive, which costs the least and still reads. Only a page with more
    /// primitives than the budget holds loses its last lines.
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
        if count == 0 || count > budget.primitives {
            return None;
        }
        budget.primitives -= count;
        let share = budget.edges.min(count * LINE_EDGES_PER_PRIMITIVE);
        let mut edges = lattice::edges(&segmented, true);
        if edges.len() > share {
            edges = lattice::edges(&segmented, false);
        } else {
            budget.edges -= edges.len();
        }
        let scored = edges
            .into_iter()
            .map(|edge| Scored {
                edge,
                recognition: self.recognizer.recognize(bits, frame, edge.region()),
                ranked: empty_ranked(),
            })
            .collect();
        Some((segmented, scored))
    }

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
        let Some((segmented, mut scored)) = self.score_line(bits, frame, line, scale, budget)
        else {
            return String::new();
        };
        self.decode_line(&segmented, &mut scored, options)
    }

    /// Decodes the scored edges of a line.
    pub(crate) fn decode_line(
        &self,
        segmented: &lattice::Segmented,
        scored: &mut [Scored],
        options: ReadOptions,
    ) -> String {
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
        let linker = Linker {
            bigrams: options.language_model.then_some(&self.bigrams),
            word_gap: decode::word_gap(scored, &path, segmented.height),
            space_gain: self.params.space_gain,
            lambda: self.params.lambda,
        };
        let reading = decode::beam(&weights, &linker, scored, nodes);
        let templates = self.recognizer.templates();
        decode::text_of(&reading, &linker, &|class| {
            templates.char_of(class as usize)
        })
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
