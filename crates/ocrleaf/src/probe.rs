use crate::bigram_file::DecodeParams;
use crate::bitmap::BitPage;
use crate::decode::Scored;
use crate::features::FEATURE_DIM;
use crate::features::Feature;
use crate::features::Scratch;
use crate::features::extract;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lattice::Segmented;
use crate::pipeline;
use crate::pipeline::binarize;
use crate::reader::Engine;
use crate::reader::PageBudget;
use crate::reader::ReadOptions;
use crate::recognizer::Cutter;
use crate::recognizer::InkBox;
use crate::recognizer::Recognition;
use crate::recognizer::Recognizer;
use crate::template_file::Params;
use crate::template_file::TemplateError;
use crate::trig::Frame;

/// A page binarized by the engine, ready to have glyphs cut out of it.
#[derive(Debug)]
pub struct ProbePage {
    bits: BitPage,
    scale: Scale,
    frame: Frame,
}

/// The shape matches of the glyphs of one line, in reading order.
#[derive(Clone, Debug)]
pub struct ProbeLine {
    glyphs: Vec<Option<Recognition>>,
}

/// Whether the top candidate of each glyph of a line was the true character, without and with the
/// line context.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hits {
    /// One flag per glyph, for the ranking by shape alone.
    pub plain: Vec<bool>,
    /// One flag per glyph, for the ranking with the line context.
    pub context: Vec<bool>,
}

/// Takes the feature vector of glyphs cut out of a probe page, the way the recognizer does, so that
/// a builder can learn from the glyphs the engine really sees.
#[derive(Debug)]
pub struct Harvester {
    cutter: Cutter,
    scratch: Scratch,
}

/// Runs the recognizer over a given template file, so that a builder can score weights on pages of
/// its own.
#[derive(Debug)]
pub struct Probe<'a> {
    recognizer: Recognizer<'a>,
}

impl Harvester {
    /// A harvester with its work areas allocated once.
    pub fn new() -> Self {
        Self {
            cutter: Cutter::new(),
            scratch: Scratch::new(),
        }
    }

    /// The feature vector of the glyph in the given box `[x0, y0, x1, y1]` of the grayscale page,
    /// or `None` when the box holds no ink.
    pub fn feature(&mut self, page: &ProbePage, rect: [f32; 4]) -> Option<Feature> {
        let region = Probe::region(page, rect);
        let (width, height, _) = self.cutter.cut(&page.bits, page.frame, region)?;
        let mut feature = [0; FEATURE_DIM];
        extract(
            self.cutter.tight(width, height),
            width,
            height,
            &mut self.scratch,
            &mut feature,
        );
        Some(feature)
    }
}

impl Default for Harvester {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> Probe<'a> {
    /// A probe over the given template file.
    pub fn new(bytes: &'a [u8]) -> Result<Self, TemplateError> {
        Ok(Self {
            recognizer: Recognizer::from_bytes(bytes)?,
        })
    }

    /// Replaces the weights the probe ranks with.
    pub fn set_params(&mut self, params: Params) {
        self.recognizer.params = params;
    }

    /// Binarizes a grayscale page the way the engine does, for a page turned by the given angle in
    /// thousandths of a degree.
    pub fn page(
        gray: &[u8],
        width: usize,
        height: usize,
        dpi: u32,
        skew_milli_degrees: i32,
    ) -> Result<ProbePage, String> {
        let spec = PageSpec { width, height, dpi };
        let (bits, scale) =
            binarize(spec, gray.chunks_exact(width)).map_err(|error| format!("{error:?}"))?;
        Ok(ProbePage {
            bits,
            scale,
            frame: Frame::new(skew_milli_degrees),
        })
    }

    fn region(page: &ProbePage, rect: [f32; 4]) -> InkBox {
        let (fx, fy) = (
            page.scale.width as f32 / page.scale.input_width as f32,
            page.scale.height as f32 / page.scale.input_height as f32,
        );
        let (x0, y0, x1, y1) = (rect[0] * fx, rect[1] * fy, rect[2] * fx, rect[3] * fy);
        let (cx, cy) = page.frame.to_frame((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let sin = (page.frame.sin_q16() as f32 / 65536.0).abs();
        let cos = page.frame.cos_q16() as f32 / 65536.0;
        let det = cos * cos - sin * sin;
        let (loose_width, loose_height) = (x1 - x0, y1 - y0);
        let width = (loose_width * cos - loose_height * sin) / det;
        let height = (loose_height * cos - loose_width * sin) / det;
        InkBox {
            x0: (cx - width / 2.0).floor() as i32 - 1,
            y0: (cy - height / 2.0).floor() as i32 - 1,
            x1: (cx + width / 2.0).ceil() as i32 + 1,
            y1: (cy + height / 2.0).ceil() as i32 + 1,
        }
    }

    /// Matches the glyphs of one line, each given by its box `[x0, y0, x1, y1]` in the pixels of
    /// the grayscale page.
    pub fn recognize_line(&mut self, page: &ProbePage, boxes: &[[f32; 4]]) -> ProbeLine {
        let glyphs = boxes
            .iter()
            .map(|&rect| {
                self.recognizer
                    .recognize(&page.bits, page.frame, Self::region(page, rect))
            })
            .collect();
        ProbeLine { glyphs }
    }

    /// Scores a line against its true characters under the current weights.
    pub fn score(&self, line: &ProbeLine, truth: &[char]) -> Hits {
        let present: Vec<Recognition> = line.glyphs.iter().flatten().copied().collect();
        let context = self.recognizer.calibrate(&present);
        let templates = self.recognizer.templates();
        let mut hits = Hits::default();
        for (glyph, &wanted) in line.glyphs.iter().zip(truth) {
            let top = |context: Option<&crate::recognizer::LineContext>| {
                glyph.as_ref().is_some_and(|recognition| {
                    let ranked = self.recognizer.rank(recognition, context);
                    templates.char_of(ranked.items[0].class as usize) == wanted
                })
            };
            hits.plain.push(top(None));
            hits.context.push(top(context.as_ref()));
        }
        hits
    }
}

/// A page whose lines are cut into lattices and recognized, ready to be decoded under any weights.
#[derive(Debug)]
pub struct ScoredPage {
    lines: Vec<(Segmented, Vec<Scored>)>,
}

/// Runs the page reader over a given template file and bigram file, so that a builder can choose
/// the weights of the decoder on pages of its own.
#[derive(Debug)]
pub struct DecodeProbe<'a> {
    reader: Engine<'a>,
}

impl<'a> DecodeProbe<'a> {
    /// A probe over the given files, which must belong together.
    pub fn new(templates: &'a [u8], bigrams: &'a [u8]) -> Result<Self, String> {
        let recognizer = Recognizer::from_bytes(templates).map_err(|e| format!("{e:?}"))?;
        let reader = Engine::with_bigrams(recognizer, bigrams).map_err(|e| format!("{e:?}"))?;
        Ok(Self { reader })
    }

    /// Cuts the lines of an upright grayscale page and recognizes every edge of every line.
    pub fn score(
        &mut self,
        gray: &[u8],
        width: usize,
        height: usize,
        dpi: u32,
    ) -> Result<ScoredPage, String> {
        let spec = PageSpec { width, height, dpi };
        let (bits, scale) =
            binarize(spec, gray.chunks_exact(width)).map_err(|error| format!("{error:?}"))?;
        let split = pipeline::find_components(&bits, scale);
        let layout = pipeline::layout_of(&bits, &split, scale, 0);
        let frame = Frame::with_quarter(layout.skew.milli_degrees, 0);
        let mut budget = PageBudget::new();
        let mut lines = Vec::new();
        for line in &layout.lines {
            if let Some(scored) = self
                .reader
                .score_line(&mut budget, &bits, frame, line, scale)
            {
                lines.push(scored);
            }
        }
        Ok(ScoredPage { lines })
    }

    /// The text of a scored page, one line per row, decoded with the given weights, with or
    /// without the language model.
    pub fn decode(
        &mut self,
        page: &mut ScoredPage,
        params: DecodeParams,
        language_model: bool,
    ) -> String {
        self.reader.params = params;
        let options = ReadOptions {
            language_model,
            orientation: false,
            ..ReadOptions::default()
        };
        let lines: Vec<String> = page
            .lines
            .iter_mut()
            .map(|(segmented, scored)| self.reader.decode_line(segmented, scored, options))
            .collect();
        lines.join("\n")
    }
}
