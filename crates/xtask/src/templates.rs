use std::error::Error;
use std::fs;
use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::time::Instant;

use ab_glyph::FontVec;
use corpus::SplitMix64;
use ocrleaf::build::ClassShape;
use ocrleaf::build::FEATURE_DIM;
use ocrleaf::build::FEATURE_NORM;
use ocrleaf::build::Params;
use ocrleaf::build::Probe;
use ocrleaf::build::Scratch;
use ocrleaf::build::TemplateData;
use ocrleaf::build::Templates;
use ocrleaf::build::extract;
use ocrleaf::build::is_full_width_mark;
use ocrleaf::build::serialize;

use crate::charset;
use crate::fonts;
use crate::harvest;
use crate::held_out;
use crate::lda;
use crate::lda::Moments;
use crate::reaches;
use crate::render;
use crate::render::SIZES;
use crate::render::VARIANTS_PER_SIZE;
use crate::render::Variant;
use crate::template_fonts;

pub const OUTPUT: &str = "crates/ocrleaf/data/templates.bin";
const THREADS: usize = 4;
const CHUNKS: usize = 64;
const HARVEST_UNITS: usize = 16;
const FULL_DIM: usize = 160;
const COARSE_DIM: usize = 32;
const DEFAULT_RIDGE: f64 = 0.05;
const MULTIPLIER_SHIFT: u32 = 28;

struct Instance {
    name: String,
    font: FontVec,
    holdout: bool,
    serif: bool,
}

/// How many moments a class has: one for each style of font. The first style is the one most
/// template fonts are in, which the centroid over all fonts already stands near, so only a later
/// style gets a centroid of its own.
pub const STYLES: usize = 2;

/// Where the samples of a class from a font of a style are summed. Only a Hangul syllable and a
/// kana are kept apart by style, and the fonts of every other character are summed together.
pub fn slot_of(c: char, class: usize, serif: bool) -> usize {
    let styled = matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{3041}'..='\u{30FF}');
    STYLES * class + usize::from(serif && styled)
}

struct Totals {
    moments: Moments,
    shapes: Vec<[f64; 3]>,
    renders: Vec<f64>,
    samples: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub threads: usize,
    pub stride: usize,
    pub only: Vec<String>,
    pub design: harvest::Design,
    pub render_sizes: Vec<f32>,
    pub ridge: f64,
    pub report_only: bool,
    pub experiment: bool,
    pub styles_only: bool,
}

impl Options {
    pub fn committed() -> Self {
        Self {
            threads: THREADS,
            stride: 1,
            only: Vec::new(),
            design: harvest::Design::committed(),
            render_sizes: SIZES.to_vec(),
            ridge: DEFAULT_RIDGE,
            report_only: false,
            experiment: false,
            styles_only: false,
        }
    }

    pub fn from_vars(var: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let mut options = Self::committed();
        if let Some(text) = var("OCRLEAF_THREADS") {
            options.threads = parse_one("OCRLEAF_THREADS", &text)?;
        }
        let mut changed = false;
        if let Some(text) = var("OCRLEAF_STRIDE") {
            options.stride = parse_one::<usize>("OCRLEAF_STRIDE", &text)?.max(1);
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_ONLY") {
            options.only = text.split(',').map(str::to_string).collect();
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_HARVEST_PTS") {
            options.design.point_sizes = parse_list("OCRLEAF_HARVEST_PTS", &text)?;
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_HARVEST_REPEATS") {
            options.design.repeats = parse_one("OCRLEAF_HARVEST_REPEATS", &text)?;
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_HARVEST_KANA") {
            options.design.kana = parse_one::<u8>("OCRLEAF_HARVEST_KANA", &text)? != 0;
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_RENDER_PX") {
            options.render_sizes = parse_list("OCRLEAF_RENDER_PX", &text)?;
            changed = true;
        }
        if let Some(text) = var("OCRLEAF_RIDGE") {
            options.ridge = parse_one("OCRLEAF_RIDGE", &text)?;
            changed = true;
        }
        if var("OCRLEAF_REPORT_ONLY").is_some() {
            options.report_only = true;
            changed = true;
        }
        options.experiment = changed;
        Ok(options)
    }
}

fn parse_one<T: FromStr>(name: &str, text: &str) -> Result<T, String> {
    text.trim()
        .parse()
        .map_err(|_| format!("{name}: cannot read {text}"))
}

fn parse_list<T: FromStr>(name: &str, text: &str) -> Result<Vec<T>, String> {
    if text.trim() == "none" {
        return Ok(Vec::new());
    }
    text.split(',').map(|part| parse_one(name, part)).collect()
}

pub fn run_units<T: Send>(
    units: usize,
    threads: usize,
    work: &(dyn Fn(usize) -> T + Sync),
) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<T>>> = Mutex::new((0..units).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(|| {
                loop {
                    let unit = next.fetch_add(1, Ordering::SeqCst);
                    if unit >= units {
                        break;
                    }
                    let result = work(unit);
                    slots.lock().unwrap()[unit] = Some(result);
                }
            });
        }
    });
    let finished = slots.into_inner().unwrap();
    finished.into_iter().map(|slot| slot.unwrap()).collect()
}

pub fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for part in parts {
        for &byte in *part {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash = (hash ^ 0xFF).wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn instances(workspace_root: &Path, only: &[String]) -> Result<Vec<Instance>, Box<dyn Error>> {
    let mut out = Vec::new();
    for (font, bytes) in template_fonts::load_all(workspace_root)? {
        if !only.is_empty() && !only.contains(&font.entry.name) {
            continue;
        }
        if font.weights.is_empty() {
            out.push(Instance {
                name: font.entry.name.clone(),
                font: render::instance(&bytes, None)?,
                holdout: font.holdout,
                serif: font.serif,
            });
        }
        for &weight in &font.weights {
            out.push(Instance {
                name: format!("{}-{weight}", font.entry.name),
                font: render::instance(&bytes, Some(weight))?,
                holdout: font.holdout,
                serif: font.serif,
            });
        }
    }
    Ok(out)
}

fn accumulate_chunk(chars: &[char], instances: &[&Instance], sizes: &[f32]) -> Totals {
    let mut moments = Moments::new(FEATURE_DIM, STYLES * chars.len());
    let mut shapes = vec![[0f64; 3]; STYLES * chars.len()];
    let mut renders = vec![0f64; STYLES * chars.len()];
    let mut scratch = Scratch::new();
    let mut feature = [0i16; FEATURE_DIM];
    let mut vector = vec![0f64; FEATURE_DIM];
    let mut samples = 0;
    for (class, &c) in chars.iter().enumerate() {
        for instance in instances {
            if !render::has_glyph(&instance.font, c) {
                continue;
            }
            let slot = slot_of(c, class, instance.serif);
            for (size_index, &em) in sizes.iter().enumerate() {
                let base = fnv1a(&[
                    instance.name.as_bytes(),
                    &(c as u32).to_le_bytes(),
                    &[size_index as u8],
                ]);
                for variant_index in 0..VARIANTS_PER_SIZE {
                    let variant = if variant_index == 0 {
                        Variant::PLAIN
                    } else {
                        Variant::random(&mut SplitMix64::new(
                            base.wrapping_add(variant_index as u64),
                        ))
                    };
                    let Some(rendered) = render::render(&instance.font, c, em, &variant) else {
                        continue;
                    };
                    extract(
                        &rendered.ink,
                        rendered.width,
                        rendered.height,
                        &mut scratch,
                        &mut feature,
                    );
                    for (slot, &value) in vector.iter_mut().zip(feature.iter()) {
                        *slot = f64::from(value) / FEATURE_NORM as f64;
                    }
                    moments.add(slot, &vector);
                    samples += 1;
                    if variant_index == 0 {
                        shapes[slot][0] += f64::from(rendered.shape.height);
                        shapes[slot][1] += f64::from(rendered.shape.offset);
                        shapes[slot][2] += f64::from(rendered.shape.width);
                        renders[slot] += 1.0;
                    }
                }
            }
        }
    }
    Totals {
        moments,
        shapes,
        renders,
        samples,
    }
}

fn harvest_pages(
    chars: &[char],
    instances: &[&Instance],
    options: &Options,
) -> Result<(Moments, usize), String> {
    let classes = chars.partition_point(|&c| c <= harvest::LAST_CHAR);
    let units = run_units(HARVEST_UNITS, options.threads, &|unit| {
        let mut moments = Moments::new(FEATURE_DIM, STYLES * classes);
        let mut samples = 0;
        for instance in instances.iter().skip(unit).step_by(HARVEST_UNITS) {
            samples += harvest::from_font(
                &instance.name,
                &instance.font,
                instance.serif,
                chars,
                &options.design,
                &mut moments,
            )?;
        }
        Ok::<_, String>((moments, samples))
    });
    let mut total = Moments::new(FEATURE_DIM, STYLES * classes);
    let mut samples = 0;
    for unit in units {
        let (moments, count) = unit?;
        total.merge_at(&moments, 0);
        samples += count;
    }
    Ok((total, samples))
}

fn quantize(values: &[f64], scale: f64) -> Vec<i8> {
    values
        .iter()
        .map(|&value| (value * scale).round().clamp(-127.0, 127.0) as i8)
        .collect()
}

fn accumulate(
    chars: &[char],
    instances: &[&Instance],
    options: &Options,
) -> Result<Totals, Box<dyn Error>> {
    let per_chunk = chars.len().div_ceil(CHUNKS);
    let ranges: Vec<(usize, usize)> = (0..CHUNKS)
        .map(|k| (k * per_chunk, ((k + 1) * per_chunk).min(chars.len())))
        .filter(|(from, to)| from < to)
        .collect();
    let results = run_units(ranges.len(), options.threads, &|index| {
        let (from, to) = ranges[index];
        accumulate_chunk(&chars[from..to], instances, &options.render_sizes)
    });
    let mut totals = Totals {
        moments: Moments::new(FEATURE_DIM, STYLES * chars.len()),
        shapes: vec![[0f64; 3]; STYLES * chars.len()],
        renders: vec![0f64; STYLES * chars.len()],
        samples: 0,
    };
    for (result, &(from, _)) in results.into_iter().zip(&ranges) {
        totals.moments.merge_at(&result.moments, STYLES * from);
        for (offset, shape) in result.shapes.iter().enumerate() {
            totals.shapes[STYLES * from + offset] = *shape;
            totals.renders[STYLES * from + offset] = result.renders[offset];
        }
        totals.samples += result.samples;
    }
    let (harvested, samples) = harvest_pages(chars, instances, options)?;
    totals.moments.merge_at(&harvested, 0);
    totals.samples += samples;
    Ok(totals)
}

fn combine(first: &Totals, second: &Totals) -> Totals {
    let mut moments = Moments::new(FEATURE_DIM, first.renders.len());
    moments.merge_at(&first.moments, 0);
    moments.merge_at(&second.moments, 0);
    let add = |a: &[[f64; 3]], b: &[[f64; 3]]| -> Vec<[f64; 3]> {
        a.iter()
            .zip(b)
            .map(|(x, y)| [x[0] + y[0], x[1] + y[1], x[2] + y[2]])
            .collect()
    };
    Totals {
        moments,
        shapes: add(&first.shapes, &second.shapes),
        renders: first
            .renders
            .iter()
            .zip(&second.renders)
            .map(|(a, b)| a + b)
            .collect(),
        samples: first.samples + second.samples,
    }
}

fn model(
    chars: &[char],
    totals: &Totals,
    ridge: f64,
    params: Params,
    threads: usize,
    started: Instant,
) -> TemplateData {
    let all = &totals.moments;
    let drawn = |slot: usize| all.count[slot] > 0.0;
    let kept: Vec<usize> = (0..chars.len())
        .filter(|&class| (0..STYLES).any(|style| drawn(STYLES * class + style)))
        .collect();
    let twice: Vec<usize> = (0..kept.len())
        .filter(|&at| (0..STYLES).all(|style| drawn(STYLES * kept[at] + style)))
        .collect();
    let styled: Vec<usize> = twice
        .iter()
        .flat_map(|&at| {
            let class = kept[at];
            (1..STYLES).map(move |style| STYLES * class + style)
        })
        .collect();
    let mut moments = Moments::new(FEATURE_DIM, kept.len());
    moments.second.copy_from_slice(&all.second);
    for (new, &class) in kept.iter().enumerate() {
        for style in 0..STYLES {
            let old = STYLES * class + style;
            moments.count[new] += all.count[old];
            let sums = &all.sums[old * FEATURE_DIM..(old + 1) * FEATURE_DIM];
            for (sum, value) in moments.sums[new * FEATURE_DIM..].iter_mut().zip(sums) {
                *sum += value;
            }
        }
    }
    eprintln!(
        "templates: {} samples, {} of {} characters have a template font, {} in two styles",
        totals.samples,
        kept.len(),
        chars.len(),
        twice.len()
    );
    let mut projection = lda::fit(&moments, FULL_DIM, ridge, threads);
    for &slot in &styled {
        let count = all.count[slot];
        let sums = &all.sums[slot * FEATURE_DIM..(slot + 1) * FEATURE_DIM];
        let placed: Vec<f64> = projection
            .matrix
            .as_chunks::<FEATURE_DIM>()
            .0
            .iter()
            .map(|row| {
                row.iter()
                    .zip(sums)
                    .map(|(a, b)| a * b / count)
                    .sum::<f64>()
            })
            .collect();
        projection.centroids.extend(placed);
    }
    eprintln!(
        "templates: fitted in {:.1}s",
        started.elapsed().as_secs_f64()
    );
    let matrix_max = projection.matrix.iter().fold(0f64, |m, v| m.max(v.abs()));
    let centroid_max = projection
        .centroids
        .iter()
        .fold(0f64, |m, v| m.max(v.abs()));
    let matrix_scale = 127.0 / matrix_max;
    let centroid_scale = 127.0 / centroid_max;
    let multiplier = (centroid_scale / matrix_scale / FEATURE_NORM as f64
        * (1u64 << MULTIPLIER_SHIFT) as f64)
        .round();
    let shape_of = |slots: &[usize]| {
        let renders = slots
            .iter()
            .map(|&slot| totals.renders[slot])
            .sum::<f64>()
            .max(1.0);
        let milli = |axis: usize| {
            let total: f64 = slots.iter().map(|&slot| totals.shapes[slot][axis]).sum();
            (total / renders * 1000.0).round() as i16
        };
        ClassShape {
            height: milli(0),
            offset: milli(1),
            width: milli(2),
        }
    };
    let shapes = kept
        .iter()
        .map(|&class| shape_of(&[STYLES * class, STYLES * class + 1]))
        .chain(styled.iter().map(|&slot| shape_of(&[slot])))
        .collect();
    TemplateData {
        chars: kept.iter().map(|&class| chars[class]).collect(),
        dim_full: FULL_DIM,
        dim_coarse: COARSE_DIM,
        multiplier: multiplier as i32,
        shift: MULTIPLIER_SHIFT,
        unit_x256: (centroid_scale * 256.0).round() as u32,
        params,
        projection: quantize(&projection.matrix, matrix_scale),
        centroids: quantize(&projection.centroids, centroid_scale),
        shapes,
        variants: twice
            .iter()
            .flat_map(|&at| [at as u32; STYLES - 1])
            .collect(),
        reaches: Vec::new(),
        bearings: Vec::new(),
        systems: Vec::new(),
        middles: Vec::new(),
    }
}

const FULL_STOP: char = '\u{3002}';
const FULL_CELL: char = '\u{53E3}';

fn drawn_shape(font: &FontVec, c: char, sizes: &[f32]) -> Option<([f64; 3], f64)> {
    if !render::has_glyph(font, c) {
        return None;
    }
    let mut total = [0f64; 3];
    let mut renders = 0f64;
    for &em in sizes {
        if let Some(rendered) = render::render(font, c, em, &Variant::PLAIN) {
            total[0] += f64::from(rendered.shape.height);
            total[1] += f64::from(rendered.shape.offset);
            total[2] += f64::from(rendered.shape.width);
            renders += 1.0;
        }
    }
    (renders > 0.0).then_some((total, renders))
}

fn sets_marks_in_the_middle(font: &FontVec, sizes: &[f32]) -> bool {
    let offset = |c: char| drawn_shape(font, c, sizes).map(|(total, renders)| total[1] / renders);
    match (offset(FULL_STOP), offset(FULL_CELL)) {
        (Some(stop), Some(cell)) => stop > cell / 2.0,
        _ => false,
    }
}

fn middle_shapes(
    chars: &[char],
    instances: &[&Instance],
    sizes: &[f32],
) -> Vec<Option<ClassShape>> {
    let (centered, names): (Vec<&FontVec>, Vec<&str>) = instances
        .iter()
        .filter(|instance| sets_marks_in_the_middle(&instance.font, sizes))
        .map(|instance| (&instance.font, instance.name.as_str()))
        .unzip();
    eprintln!(
        "templates: full-width marks stand in the middle in {}",
        names.join(", ")
    );
    chars
        .iter()
        .map(|&c| {
            let mut total = [0f64; 3];
            let mut renders = 0f64;
            for (drawn, count) in centered
                .iter()
                .filter_map(|font| drawn_shape(font, c, sizes))
            {
                for (sum, value) in total.iter_mut().zip(drawn) {
                    *sum += value;
                }
                renders += count;
            }
            let milli = |value: f64| (value / renders * 1000.0).round() as i16;
            (renders > 0.0).then(|| ClassShape {
                height: milli(total[0]),
                offset: milli(total[1]),
                width: milli(total[2]),
            })
        })
        .collect()
}

fn middles(
    kept: &[char],
    shapes: &[ClassShape],
    chars: &[char],
    centered: &[Option<ClassShape>],
) -> Vec<(u32, ClassShape)> {
    kept.iter()
        .zip(shapes)
        .enumerate()
        .filter(|&(_, (&c, &shape))| is_full_width_mark(c, shape))
        .filter_map(|(class, (c, &shape))| {
            let middle = chars.binary_search(c).ok().and_then(|at| centered[at])?;
            (middle != shape).then_some((class as u32, middle))
        })
        .collect()
}

fn bearings_of(chars: &[char], instances: &[&Instance]) -> Vec<Vec<[f64; 2]>> {
    chars
        .iter()
        .map(|&c| {
            instances
                .iter()
                .filter_map(|instance| reaches::bearings(&instance.font, c))
                .collect()
        })
        .collect()
}

fn kept_bearings(kept: &[char], chars: &[char], bearings: &[Vec<[f64; 2]>]) -> Vec<Vec<[f64; 2]>> {
    kept.iter()
        .map(|c| {
            chars
                .binary_search(c)
                .map_or_else(|_| Vec::new(), |at| bearings[at].clone())
        })
        .collect()
}

fn restyled(committed: &[u8], chars: &[char], totals: &Totals) -> Result<TemplateData, String> {
    let held = Templates::parse(committed).map_err(|error| format!("{error:?}"))?;
    if !held.chars().chars().eq(chars.iter().copied()) {
        return Err("the committed templates hold another character set".into());
    }
    let all = &totals.moments;
    let signed = |bytes: &[u8]| bytes.iter().map(|&byte| byte as i8).collect::<Vec<i8>>();
    let mut data = TemplateData {
        chars: chars.to_vec(),
        dim_full: held.dim_full,
        dim_coarse: held.dim_coarse,
        multiplier: held.multiplier as i32,
        shift: held.shift,
        unit_x256: held.unit_x256,
        params: held.params,
        projection: (0..held.dim_full)
            .flat_map(|row| signed(held.projection_row(row)))
            .collect(),
        centroids: Vec::new(),
        shapes: Vec::new(),
        variants: Vec::new(),
        reaches: Vec::new(),
        bearings: Vec::new(),
        systems: Vec::new(),
        middles: Vec::new(),
    };
    for class in 0..held.classes {
        data.centroids.extend(signed(held.coarse(class)));
        data.centroids.extend(signed(held.fine(class)));
        data.shapes.push(held.shape(class));
    }
    let scale = held.multiplier as f64 / (1u64 << held.shift) as f64 * FEATURE_NORM as f64;
    for class in 0..chars.len() {
        if !(0..STYLES).all(|style| all.count[STYLES * class + style] > 0.0) {
            continue;
        }
        for slot in STYLES * class + 1..STYLES * (class + 1) {
            let count = all.count[slot];
            let sums = &all.sums[slot * FEATURE_DIM..(slot + 1) * FEATURE_DIM];
            for row in 0..held.dim_full {
                let placed: f64 = held
                    .projection_row(row)
                    .iter()
                    .zip(sums)
                    .map(|(&weight, &sum)| f64::from(weight as i8) * sum / count)
                    .sum();
                data.centroids
                    .push((placed * scale).round().clamp(-127.0, 127.0) as i8);
            }
            let renders = totals.renders[slot].max(1.0);
            let milli = |value: f64| (value / renders * 1000.0).round() as i16;
            data.shapes.push(ClassShape {
                height: milli(totals.shapes[slot][0]),
                offset: milli(totals.shapes[slot][1]),
                width: milli(totals.shapes[slot][2]),
            });
            data.variants.push(class as u32);
        }
    }
    eprintln!(
        "templates: {} style centroids placed in the committed projection",
        data.variants.len()
    );
    Ok(data)
}

pub fn build(
    workspace_root: &Path,
    options: &Options,
) -> Result<Option<TemplateData>, Box<dyn Error>> {
    let started = Instant::now();
    let (stride, ridge, threads) = (options.stride, options.ridge, options.threads);
    let eval_fonts =
        fonts::parse_fonts(&fs::read_to_string(workspace_root.join("eval/fonts.tsv"))?)?;
    let template_list = template_fonts::parse_template_fonts(&fs::read_to_string(
        workspace_root.join(template_fonts::TEMPLATE_FONTS_TSV),
    )?)?;
    let shared = template_fonts::overlaps(&template_list, &eval_fonts);
    if !shared.is_empty() {
        return Err(shared.join("; ").into());
    }
    let charset = charset::build(workspace_root)?;
    eprintln!(
        "templates: character set holds {} characters, {} Hangul syllables and {} hanzi",
        charset.chars.len(),
        charset.hangul,
        charset.hanzi
    );
    let chars: Vec<char> = charset
        .chars
        .iter()
        .copied()
        .enumerate()
        .filter(|&(index, c)| c <= harvest::LAST_CHAR || index % stride.max(1) == 0)
        .map(|(_, c)| c)
        .collect();
    let (held_out, trained): (Vec<Instance>, Vec<Instance>) =
        instances(workspace_root, &options.only)?
            .into_iter()
            .partition(|instance| instance.holdout);
    eprintln!(
        "templates: {} characters, {} training and {} held-out font instances, loaded in {:.1}s",
        chars.len(),
        trained.len(),
        held_out.len(),
        started.elapsed().as_secs_f64()
    );
    let trained_refs: Vec<&Instance> = trained.iter().collect();
    let held_refs: Vec<&Instance> = held_out.iter().collect();
    let drawn: Vec<&Instance> = trained_refs.iter().chain(&held_refs).copied().collect();
    let bearings = bearings_of(&chars, &drawn);
    let centered = middle_shapes(&chars, &drawn, &options.render_sizes);
    let training = accumulate(&chars, &trained_refs, options)?;
    let holding = accumulate(&chars, &held_refs, options)?;
    eprintln!(
        "templates: rendered in {:.1}s",
        started.elapsed().as_secs_f64()
    );

    let params = fs::read(workspace_root.join(OUTPUT))
        .ok()
        .and_then(|committed| Templates::parse(&committed).ok().map(|found| found.params))
        .unwrap_or_default();
    eprintln!("templates: keeping the weights {params:?}");
    if !held_out.is_empty() && !options.styles_only {
        let trained_only = model(&chars, &training, ridge, params, threads, started);
        let bytes = serialize(&trained_only);
        let mut probe = Probe::new(&bytes).map_err(|error| format!("{error:?}"))?;
        let names: Vec<String> = held_out.iter().map(|i| i.name.clone()).collect();
        eprintln!(
            "templates: measuring on held-out fonts {}",
            names.join(", ")
        );
        let groups = held_out::groups(
            held_out
                .into_iter()
                .map(|instance| (instance.name, instance.font))
                .collect(),
            &trained_only.chars,
            &mut probe,
        )?;
        for line in held_out::report(&mut probe, params, &groups) {
            eprintln!("templates: held out {line}");
        }
    }
    if options.report_only {
        return Ok(None);
    }
    let everything = combine(&training, &holding);
    let mut data = if options.styles_only {
        let committed = fs::read(workspace_root.join(OUTPUT))?;
        restyled(&committed, &chars, &everything)?
    } else {
        model(&chars, &everything, ridge, params, threads, started)
    };
    let found = kept_bearings(&data.chars, &chars, &bearings);
    data.reaches = reaches::reaches(&data.chars, &found);
    data.bearings = reaches::means(&found);
    data.systems = charset::systems(workspace_root, &data.chars)?;
    data.middles = middles(&data.chars, &data.shapes, &chars, &centered);
    Ok(Some(data))
}

fn same_file(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => first == second,
    }
}

pub fn write_styles(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    write_with(workspace_root, true)
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    write_with(workspace_root, false)
}

fn write_with(workspace_root: &Path, styles_only: bool) -> Result<Vec<String>, Box<dyn Error>> {
    let started = Instant::now();
    let mut options = Options::from_vars(&|name| std::env::var(name).ok())?;
    options.styles_only = styles_only;
    let committed = workspace_root.join(OUTPUT);
    let target = std::env::var("OCRLEAF_OUT")
        .map(|path| Path::new(&path).to_path_buf())
        .unwrap_or_else(|_| committed.clone());
    if options.experiment && !options.report_only && same_file(&target, &committed) {
        return Err(
            "an OCRLEAF_ setting that changes the templates is set, so the committed file is not written; set OCRLEAF_OUT to another path"
                .into(),
        );
    }
    let Some(data) = build(workspace_root, &options)? else {
        eprintln!("templates: report only, nothing written");
        return Ok(Vec::new());
    };
    let bytes = serialize(&data);
    Templates::parse(&bytes)
        .map_err(|error| format!("the built file does not parse: {error:?}"))?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&target, &bytes)?;
    eprintln!(
        "templates: wrote {} bytes for {} classes to {} in {:.1}s",
        bytes.len(),
        data.chars.len(),
        target.display(),
        started.elapsed().as_secs_f64()
    );
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "templates.test.rs"]
mod tests;
