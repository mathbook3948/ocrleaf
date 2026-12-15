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
use crate::orient;
use crate::rules;
use crate::rules::Rule;
use crate::skew;
use crate::skew::Skew;
use crate::trig::Frame;

/// What the stages learned about a page.
#[derive(Debug)]
pub(crate) struct Layout {
    pub(crate) scale: Scale,
    pub(crate) quarter: u8,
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

/// Finds the text components and the line art of a packed page.
pub(crate) fn find_components(bits: &BitPage, scale: Scale) -> rules::Split {
    let all = components::extract(bits, rules::speck_pixels(scale), MAX_COMPONENTS);
    rules::split(&all, scale)
}

/// Runs the stages after the components on a page seen after `quarter` quarter turns. Rules are
/// found only on the upright page, since they are traced on the pixels of the page itself.
pub(crate) fn layout_of(bits: &BitPage, split: &rules::Split, scale: Scale, quarter: u8) -> Layout {
    let turned: Vec<components::Component> = if quarter == 0 {
        Vec::new()
    } else {
        split
            .text
            .iter()
            .map(|component| orient::turn_component(component, quarter, scale))
            .collect()
    };
    let text: &[components::Component] = if quarter == 0 { &split.text } else { &turned };
    let skew = skew::estimate(text, scale);
    let frame = Frame::with_quarter(skew.milli_degrees, quarter);
    let found = if quarter == 0 {
        rules::find_rules(bits, text, &split.line_art, frame, scale)
    } else {
        Vec::new()
    };
    let lines = lines::build_lines(text, &found, frame, scale);
    Layout {
        scale,
        quarter,
        skew,
        lines,
        rules: found,
    }
}

/// Runs the stages after binarization on a packed page.
pub(crate) fn analyze_bits(bits: &BitPage, scale: Scale) -> Layout {
    let split = find_components(bits, scale);
    layout_of(bits, &split, scale, 0)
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
