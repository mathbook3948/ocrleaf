use crate::binarize::Binarizer;
use crate::bitmap::BitPage;
use crate::components;
use crate::components::MAX_COMPONENTS;
use crate::error::StageError;
use crate::input::PageSpec;
use crate::input::Resampler;
use crate::input::Scale;
use crate::lines;
use crate::lines::Line;
use crate::rules;
use crate::rules::Rule;
use crate::skew;
use crate::skew::Skew;
use crate::trig::Frame;

/// What the stages learned about a page.
#[derive(Debug)]
pub(crate) struct Layout {
    pub(crate) scale: Scale,
    pub(crate) skew: Skew,
    pub(crate) lines: Vec<Line>,
    pub(crate) rules: Vec<Rule>,
}

/// Streams the rows through resolution normalization and binarization into a packed page.
pub(crate) fn binarize<'a>(
    spec: PageSpec,
    rows: impl IntoIterator<Item = &'a [u8]>,
) -> Result<(BitPage, Scale), StageError> {
    let mut resampler = Resampler::new(spec)?;
    let scale = resampler.scale();
    let mut binarizer = Binarizer::new(scale.width, scale.height, scale.dpi);
    for row in rows {
        resampler.push(row, &mut |normalized| binarizer.push(normalized))?;
    }
    resampler.finish()?;
    Ok((binarizer.finish(), scale))
}

/// Runs the stages after binarization on a packed page.
pub(crate) fn analyze_bits(bits: &BitPage, scale: Scale) -> Layout {
    let all = components::extract(bits, rules::speck_pixels(scale), MAX_COMPONENTS);
    let split = rules::split(&all, scale);
    drop(all);
    let skew = skew::estimate(&split.text, scale);
    let frame = Frame::new(skew.milli_degrees);
    let found = rules::find_rules(bits, &split.text, &split.line_art, frame, scale);
    let lines = lines::build_lines(&split.text, &found, frame, scale);
    Layout {
        scale,
        skew,
        lines,
        rules: found,
    }
}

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
