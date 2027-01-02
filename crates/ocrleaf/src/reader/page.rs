use crate::bitmap::BitPage;
use crate::budget::Exceeded;
use crate::budget::Governor;
use crate::decode;
#[cfg(test)]
use crate::input::PageSpec;
use crate::input::Scale;
use crate::lines;
use crate::lines::Line;
use crate::options::DEFAULT_MIN_PERMILLE;
use crate::orient;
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
use crate::script::Systems;
use crate::script::Tally;
use crate::shapes::FloatBox;
use crate::stats::weighted_median;
use crate::tables;
use crate::tables::Placed;
use crate::tables::Segment;
use crate::text;
use crate::text::Text;
use crate::texture;
use crate::texture::LineRead;
use crate::trig::Frame;

pub(super) const PAGE_SCRIPT_MASS: u32 = 16;
const FULL_PERMILLE: u32 = 1000;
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
        width: frame_box.x1 - frame_box.x0,
        height: frame_box.y1 - frame_box.y0,
        glyphs,
        kept: words
            .iter()
            .filter(|(_, permille)| *permille >= DEFAULT_MIN_PERMILLE)
            .map(|(word, _)| word.chars)
            .sum(),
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

fn segment_in_frame(rule: &rules::Rule, found_in: Frame, frame: Frame, scale: Scale) -> Segment {
    let (start, end) = (rule.start as f32, rule.end as f32 + 1.0);
    let across = rule.position as f32 + 0.5;
    let ends = if rule.horizontal {
        [(start, across), (end, across)]
    } else {
        [(across, start), (across, end)]
    };
    let [(ax, ay), (bx, by)] = ends.map(|(x, y)| {
        let (px, py) = found_in.to_image(x, y);
        let (vx, vy) = orient::turn_point(px, py, frame.quarter(), scale);
        frame.to_frame(vx, vy)
    });
    if (bx - ax).abs() >= (by - ay).abs() {
        Segment {
            horizontal: true,
            at: (ay + by) / 2.0,
            from: ax.min(bx),
            to: ax.max(bx),
            art: rule.art,
        }
    } else {
        Segment {
            horizontal: false,
            at: (ax + bx) / 2.0,
            from: ay.min(by),
            to: ay.max(by),
            art: rule.art,
        }
    }
}

fn page_tables(
    lines: &[text::Line],
    placed: &[(FloatBox, Vec<FloatBox>)],
    found: &[rules::Rule],
    found_in: Frame,
    frame: Frame,
    scale: Scale,
    governor: &mut Governor,
) -> Result<Vec<text::Table>, Exceeded> {
    let words: usize = placed.iter().map(|(_, boxes)| boxes.len()).sum();
    let scratch = found.len() * size_of::<Segment>()
        + placed.len() * (size_of::<Placed>() + size_of::<f32>() + 2 * size_of::<usize>())
        + words * size_of::<(FloatBox, &str)>();
    governor.charge(scratch)?;
    let segments: Vec<Segment> = found
        .iter()
        .map(|rule| segment_in_frame(rule, found_in, frame, scale))
        .collect();
    let mut heights: Vec<f32> = placed.iter().map(|(bounds, _)| bounds.height()).collect();
    heights.sort_by(f32::total_cmp);
    let height = heights.get(heights.len() / 2).copied().unwrap_or(0.0);
    let page: Vec<Placed> = lines
        .iter()
        .zip(placed)
        .map(|(line, (bounds, boxes))| Placed {
            bounds: *bounds,
            words: boxes
                .iter()
                .copied()
                .zip(line.words.iter().map(|word| word.text.as_str()))
                .collect(),
        })
        .collect();
    let mut tables = Vec::new();
    let found_tables = tables::find_tables(&page, &segments, height);
    governor.spend()?;
    for table in found_tables {
        let cells: usize = table.rows.iter().flatten().map(String::capacity).sum();
        governor.charge(cells + table.lines.len() * size_of::<usize>())?;
        tables.push(text::Table {
            bounds: lines::to_input_bounds(&table.bounds, frame, scale).into(),
            lines: table.lines,
            rows: table.rows,
        });
    }
    governor.release(scratch);
    Ok(tables)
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
) -> Result<Option<(text::Line, Vec<FloatBox>)>, Exceeded> {
    let (words, boxes): (Vec<text::Word>, Vec<FloatBox>) = words
        .into_iter()
        .filter(|(_, permille)| *permille >= min_permille)
        .map(|(word, permille)| {
            let frame_box = FloatBox {
                x0: word.x0 as f32,
                y0: word.y0 as f32,
                x1: word.x1 as f32,
                y1: word.y1 as f32,
            };
            let built = text::Word {
                text: word.text,
                bounds: lines::to_input_bounds(&frame_box, sheet.frame, sheet.scale).into(),
                confidence: f32::from(permille) / 1000.0,
            };
            (built, frame_box)
        })
        .unzip();
    if words.is_empty() {
        governor.release(held);
        return Ok(None);
    }
    let joined = words.iter().map(|word| word.text.len() + 1).sum::<usize>();
    let planned = joined.saturating_add(
        words.len() * (size_of::<&str>() + size_of::<text::Word>() + size_of::<FloatBox>()),
    );
    governor.charge(planned)?;
    let texts: Vec<&str> = words.iter().map(|word| word.text.as_str()).collect();
    let built = text::Line {
        text: texts.join(" "),
        bounds: line.bounds.into(),
        words,
    };
    let actual = line_bytes(&built) + boxes.capacity() * size_of::<FloatBox>();
    governor.release(held);
    if actual > planned {
        governor.charge(actual - planned)?;
    } else {
        governor.release(planned - actual);
    }
    Ok(Some((built, boxes)))
}

fn components_within(
    bits: &BitPage,
    scale: Scale,
    max_components: usize,
    governor: &mut Governor,
) -> Result<(rules::Split, usize), Exceeded> {
    let sweep = scale.width.saturating_mul(SWEEP_COLUMN_BYTES);
    governor.charge(sweep)?;
    let affordable = governor.available() / COMPONENT_BYTES;
    if affordable == 0 && max_components > 0 {
        return Err(Exceeded::Memory);
    }
    let limit = max_components.min(affordable);
    let phase = limit * COMPONENT_BYTES;
    governor.charge(phase)?;
    let split = pipeline::find_components_within(bits, scale, limit);
    governor.release(sweep);
    governor.spend()?;
    Ok((split, phase))
}

/// The height of the text of a packed page in its own pixels, where half of the text by width
/// stands in lines no taller, or zero for a page that shows no line.
pub(crate) fn text_height(
    bits: &BitPage,
    scale: Scale,
    max_components: usize,
    governor: &mut Governor,
) -> Result<u32, Exceeded> {
    let (split, phase) = components_within(bits, scale, max_components, governor)?;
    let layout = pipeline::layout_of(bits, &split, scale, 0, lines::Bands::Join);
    let sizes = layout.lines.iter().map(|line| {
        let frame_box = line.frame_box;
        (
            frame_box.height().round() as u32,
            (frame_box.x1 - frame_box.x0) as u32,
        )
    });
    let height = weighted_median(sizes);
    governor.release(phase);
    governor.spend()?;
    Ok(height)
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
    let (split, phase) = components_within(bits, scale, options.max_components, governor)?;
    let layout = if options.orientation {
        engine.choose_orientation(governor, bits, &split, scale)?.1
    } else {
        pipeline::layout_of(bits, &split, scale, 0, lines::Bands::Join)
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
    let mut placed: Vec<(FloatBox, Vec<FloatBox>)> = Vec::with_capacity(layout.lines.len());
    let mut options = options;
    let mut shown = Tally::default();
    let mut systems = Systems::default();
    let mut reads: Vec<LineRead> = Vec::with_capacity(layout.lines.len());
    let mut owners: Vec<usize> = Vec::with_capacity(layout.lines.len());
    let mut waiting: Vec<(usize, &Line, Option<u32>)> = Vec::new();
    engine.gaps = PageGaps::default();
    let mut ended: Option<(FloatBox, u32)> = None;
    for line in &layout.lines {
        engine.gaps.waiting = false;
        options.above = engine.above(ended, &line.frame_box);
        let (words, held) = engine.read_line_words(governor, &mut budget, sheet, line, options)?;
        governor.spend()?;
        if let Some(read) = line_read(line, &words) {
            reads.push(read);
        }
        for (word, permille) in &words {
            shown.add(&word.text, u32::from(*permille));
            systems.take(word.systems, u32::from(*permille));
        }
        options.script_prior = shown.prior(PAGE_SCRIPT_MASS);
        options.systems_seen = systems.prior(FULL_PERMILLE, PAGE_SCRIPT_MASS);
        options.page_gap = engine.gaps.shown.mean();
        options.page_digits = engine.gaps.digits;
        options.page_pitch = engine.gaps.pitches.mean();
        options.page_syllable_pitch = engine.gaps.syllables.mean();
        let above = options.above;
        ended = words.last().map(|(word, _)| (line.frame_box, word.last));
        let undecided = engine.gaps.waiting;
        let Some((built, boxes)) =
            page_line(governor, sheet, line, words, held, options.min_permille)?
        else {
            continue;
        };
        owners.push(reads.len() - 1);
        if undecided {
            waiting.push((lines.len(), line, above));
        }
        lines.push(built);
        placed.push((line.frame_box, boxes));
    }
    if options.page_gap > 0 || options.page_digits.any() {
        for (at, line, above) in waiting {
            options.above = above;
            let (words, held) =
                engine.read_line_words(governor, &mut budget, sheet, line, options)?;
            governor.spend()?;
            if let Some(read) = line_read(line, &words) {
                reads[owners[at]] = read;
            }
            let rebuilt = page_line(governor, sheet, line, words, held, options.min_permille)?;
            if let Some((built, boxes)) = rebuilt {
                governor.release(line_bytes(&lines[at]));
                lines[at] = built;
                placed[at].1 = boxes;
            }
        }
    }
    let textures = texture::texture_lines(&reads);
    let kept: Vec<bool> = owners
        .iter()
        .map(|&owner| !textures.get(owner).copied().unwrap_or(false))
        .collect();
    let mut at = 0;
    lines.retain(|line| {
        at += 1;
        if !kept[at - 1] {
            governor.release(line_bytes(line));
        }
        kept[at - 1]
    });
    let mut at = 0;
    placed.retain(|_| {
        at += 1;
        kept[at - 1]
    });
    let tables = page_tables(&lines, &placed, &found, upright, frame, scale, governor)?;
    let rules = found
        .iter()
        .map(|rule| rule_in_input(rule, upright, scale))
        .collect();
    Ok(Text {
        lines,
        rules,
        tables,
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
