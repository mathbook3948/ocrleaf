use crate::binarize::Binarizer;
use crate::bitmap::BitPage;
use crate::components;
#[cfg(test)]
use crate::components::MAX_COMPONENTS;
use crate::error::StageError;
use crate::input;
use crate::input::PageSpec;
use crate::input::Resampler;
use crate::input::Scale;
use crate::lines;
use crate::lines::Line;
use crate::orient;
use crate::rules;
use crate::rules::Rule;
use crate::skew;
use crate::skew::Skew;
use crate::trig::Frame;
use crate::work;

/// What the stages learned about a page.
#[derive(Debug)]
pub(crate) struct Layout {
    pub(crate) scale: Scale,
    pub(crate) quarter: u8,
    pub(crate) skew: Skew,
    pub(crate) lines: Vec<Line>,
    pub(crate) rules: Vec<Rule>,
}

#[derive(Debug)]
struct Grayscale {
    resampler: Resampler,
    binarizer: Binarizer,
    unpacked: Vec<u8>,
}

#[derive(Debug)]
struct Packed {
    page: BitPage,
    words: Vec<u64>,
}

#[derive(Debug)]
enum Source {
    Fresh,
    Gray(Box<Grayscale>),
    Bits(Packed),
}

/// Takes the rows of a page one at a time, as 8-bit gray or as packed 1-bit, and ends with the
/// packed page the stages read. Gray rows pass through resolution normalization and adaptive
/// binarization. Packed rows already are 1-bit, so at a resolution the stages accept they are
/// copied into the page as they are, and otherwise they go through resolution normalization
/// as black and white gray first. The rows of one page are all of one kind.
#[derive(Debug)]
pub(crate) struct Intake {
    spec: PageSpec,
    scale: Scale,
    received: usize,
    source: Source,
}

impl Intake {
    pub(crate) fn new(spec: PageSpec) -> Result<Self, StageError> {
        Ok(Self {
            spec,
            scale: input::scale_of(spec)?,
            received: 0,
            source: Source::Fresh,
        })
    }

    pub(crate) fn scale(&self) -> Scale {
        self.scale
    }

    fn grayscale(&self) -> Result<Box<Grayscale>, StageError> {
        let resampler = Resampler::new(self.spec)?;
        let scale = resampler.scale();
        Ok(Box::new(Grayscale {
            resampler,
            binarizer: Binarizer::new(scale.width, scale.height, scale.dpi),
            unpacked: Vec::new(),
        }))
    }

    /// Takes the next row of 8-bit gray, where 0 is black and 255 is white.
    pub(crate) fn push_gray(&mut self, row: &[u8]) -> Result<(), StageError> {
        if matches!(self.source, Source::Fresh) {
            self.source = Source::Gray(self.grayscale()?);
        }
        let Source::Gray(gray) = &mut self.source else {
            return Err(StageError::MixedRows);
        };
        let Grayscale {
            resampler,
            binarizer,
            ..
        } = &mut **gray;
        resampler.push(row, &mut |normalized| binarizer.push(normalized))?;
        self.received += 1;
        Ok(())
    }

    /// Takes the next row of packed 1-bit, where the first column is the high bit of the first
    /// byte, 0 is black and 1 is white, as in PDF.
    pub(crate) fn push_bits(&mut self, row: &[u8]) -> Result<(), StageError> {
        if matches!(self.source, Source::Fresh) {
            self.source = if self.scale.dpi == self.spec.dpi {
                let page = BitPage::with_rows(self.scale.width, self.scale.height);
                let words = vec![0; page.words_per_row()];
                Source::Bits(Packed { page, words })
            } else {
                let mut gray = self.grayscale()?;
                gray.unpacked = vec![0; self.spec.width];
                Source::Gray(gray)
            };
        }
        if row.len() != self.spec.width.div_ceil(8) || self.received >= self.spec.height {
            return Err(StageError::BadRows);
        }
        match &mut self.source {
            Source::Bits(Packed { page, words }) => {
                work::add(row.len() as u64);
                for (word, bytes) in words.iter_mut().zip(row.chunks(8)) {
                    let mut raw = [0u8; 8];
                    for (slot, byte) in raw.iter_mut().zip(bytes) {
                        *slot = !byte.reverse_bits();
                    }
                    *word = u64::from_le_bytes(raw);
                }
                if let Some(last) = words.last_mut() {
                    let used = self.spec.width % 64;
                    if used != 0 {
                        *last &= (1u64 << used) - 1;
                    }
                }
                page.push_row(words);
            }
            Source::Gray(gray) => {
                let Grayscale {
                    resampler,
                    binarizer,
                    unpacked,
                } = &mut **gray;
                if unpacked.is_empty() {
                    return Err(StageError::MixedRows);
                }
                for (x, slot) in unpacked.iter_mut().enumerate() {
                    *slot = if row[x / 8] >> (7 - x % 8) & 1 == 1 {
                        255
                    } else {
                        0
                    };
                }
                resampler.push(unpacked, &mut |normalized| binarizer.push(normalized))?;
            }
            Source::Fresh => return Err(StageError::BadRows),
        }
        self.received += 1;
        Ok(())
    }

    /// Checks that every declared row arrived and hands over the packed page.
    pub(crate) fn finish(self) -> Result<(BitPage, Scale), StageError> {
        if self.received != self.spec.height {
            return Err(StageError::BadRows);
        }
        match self.source {
            Source::Fresh => Err(StageError::BadRows),
            Source::Bits(packed) => Ok((packed.page, self.scale)),
            Source::Gray(gray) => {
                gray.resampler.finish()?;
                Ok((gray.binarizer.finish(), self.scale))
            }
        }
    }
}

/// Streams the rows through resolution normalization and binarization into a packed page.
#[cfg(any(test, feature = "build"))]
pub(crate) fn binarize<'a>(
    spec: PageSpec,
    rows: impl IntoIterator<Item = &'a [u8]>,
) -> Result<(BitPage, Scale), StageError> {
    let mut intake = Intake::new(spec)?;
    for row in rows {
        intake.push_gray(row)?;
    }
    intake.finish()
}

/// Finds the text components and the line art of a packed page.
#[cfg(test)]
pub(crate) fn find_components(bits: &BitPage, scale: Scale) -> rules::Split {
    let all = components::extract(bits, rules::speck_pixels(scale), MAX_COMPONENTS);
    rules::split(&all, scale)
}

/// Finds the text components and the line art of a packed page, keeping the `limit` largest
/// components when it holds more than that, so that a page of noise yields what can be read.
pub(crate) fn find_components_within(bits: &BitPage, scale: Scale, limit: usize) -> rules::Split {
    let all = components::extract(bits, rules::speck_pixels(scale), limit);
    rules::split(&all, scale)
}

/// Runs the stages after the components on a page seen after `quarter` quarter turns. Rules are
/// found only on the upright page, since they are traced on the pixels of the page itself.
pub(crate) fn layout_of(
    bits: &BitPage,
    split: &rules::Split,
    scale: Scale,
    quarter: u8,
    bands: lines::Bands,
) -> Layout {
    let turn = |parts: &[components::Component]| {
        let mut turned: Vec<components::Component> = parts
            .iter()
            .map(|component| orient::turn_component(component, quarter, scale))
            .collect();
        turned.sort_by_key(|c| (c.y0, c.x0, c.y1, c.x1));
        turned
    };
    let (turned, turned_drawing) = if quarter == 0 {
        (Vec::new(), Vec::new())
    } else {
        (turn(&split.text), turn(&split.drawing))
    };
    let text: &[components::Component] = if quarter == 0 { &split.text } else { &turned };
    let drawing: &[components::Component] = if quarter == 0 {
        &split.drawing
    } else {
        &turned_drawing
    };
    let skew = skew::estimate(text, orient::turned_scale(scale, quarter));
    let frame = Frame::with_quarter(skew.milli_degrees, quarter);
    let found = if quarter == 0 {
        rules::find_rules(bits, text, &split.line_art, frame, scale)
    } else {
        Vec::new()
    };
    let lines = lines::build_lines(text, drawing, &found, frame, scale, bands);
    Layout {
        scale,
        quarter,
        skew,
        lines,
        rules: found,
    }
}

#[cfg(test)]
/// Runs the stages after binarization on a packed page.
pub(crate) fn analyze_bits(bits: &BitPage, scale: Scale) -> Layout {
    let split = find_components(bits, scale);
    layout_of(bits, &split, scale, 0, lines::Bands::Join)
}

#[cfg(test)]
/// Runs every stage on a page whose rows are handed over one at a time.
pub(crate) fn analyze<'a>(
    spec: PageSpec,
    rows: impl IntoIterator<Item = &'a [u8]>,
) -> Result<Layout, StageError> {
    let (bits, scale) = binarize(spec, rows)?;
    Ok(analyze_bits(&bits, scale))
}

#[cfg(test)]
#[path = "pipeline.test.rs"]
mod tests;
