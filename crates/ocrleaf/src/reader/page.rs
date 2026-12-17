use crate::bitmap::BitPage;
use crate::budget::Exceeded;
use crate::budget::Governor;
use crate::decode;
#[cfg(test)]
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lines;
use crate::lines::Line;
use crate::pipeline;
use crate::reader::COMPONENT_BYTES;
use crate::reader::Engine;
use crate::reader::PageBudget;
use crate::reader::PageGaps;
use crate::reader::ReadError;
use crate::reader::ReadOptions;
use crate::reader::SWEEP_COLUMN_BYTES;
use crate::reader::Sheet;
use crate::reader::layout_frame;
use crate::rules;
use crate::script::Tally;
use crate::shapes::FloatBox;
use crate::text;
use crate::text::Text;
use crate::texture;
use crate::texture::LineRead;
use crate::trig::Frame;

pub(super) const PAGE_SCRIPT_MASS: u32 = 16;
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
