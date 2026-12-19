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
use ocrleaf::build::serialize;

use crate::charset;
use crate::fonts;
use crate::harvest;
use crate::held_out;
use crate::lda;
use crate::lda::Moments;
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
}

struct Totals {
    moments: Moments,
    shapes: Vec<[f64; 3]>,
    renders: Vec<f64>,
    samples: usize,
}

struct ChunkResult {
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

fn run_units<T: Send>(
    units: usize,
    threads: usize,
    work: &(dyn Fn(usize) -> T + Sync),
) -> Result<Vec<T>, String> {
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
                    if let Ok(mut finished) = slots.lock() {
                        finished[unit] = Some(result);
                    }
                }
            });
        }
    });
    let finished = slots
        .into_inner()
        .map_err(|_| "a worker panicked".to_string())?;
    finished
        .into_iter()
        .map(|slot| slot.ok_or_else(|| "a unit produced nothing".to_string()))
        .collect()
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
            });
        }
        for &weight in &font.weights {
            out.push(Instance {
                name: format!("{}-{weight}", font.entry.name),
                font: render::instance(&bytes, Some(weight))?,
                holdout: font.holdout,
            });
        }
    }
    Ok(out)
}

fn accumulate_chunk(chars: &[char], instances: &[&Instance], sizes: &[f32]) -> ChunkResult {
    let mut moments = Moments::new(FEATURE_DIM, chars.len());
    let mut shapes = vec![[0f64; 3]; chars.len()];
    let mut renders = vec![0f64; chars.len()];
    let mut scratch = Scratch::new();
    let mut feature = [0i16; FEATURE_DIM];
    let mut vector = vec![0f64; FEATURE_DIM];
    let mut samples = 0;
    for (class, &c) in chars.iter().enumerate() {
        for instance in instances {
            if !render::has_glyph(&instance.font, c) {
                continue;
            }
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
                    moments.add(class, &vector);
                    samples += 1;
                    if variant_index == 0 {
                        shapes[class][0] += f64::from(rendered.shape.height);
                        shapes[class][1] += f64::from(rendered.shape.offset);
                        shapes[class][2] += f64::from(rendered.shape.width);
                        renders[class] += 1.0;
                    }
                }
            }
        }
    }
    ChunkResult {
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
        let mut moments = Moments::new(FEATURE_DIM, classes);
        let mut samples = 0;
        for instance in instances.iter().skip(unit).step_by(HARVEST_UNITS) {
            samples += harvest::from_font(
                &instance.name,
                &instance.font,
                chars,
                &options.design,
                &mut moments,
            )?;
        }
        Ok::<_, String>((moments, samples))
    })?;
    let mut total = Moments::new(FEATURE_DIM, classes);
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
    })?;
    let mut totals = Totals {
        moments: Moments::new(FEATURE_DIM, chars.len()),
        shapes: vec![[0f64; 3]; chars.len()],
        renders: vec![0f64; chars.len()],
        samples: 0,
    };
    for (result, &(from, _)) in results.into_iter().zip(&ranges) {
        totals.moments.merge_at(&result.moments, from);
        for (offset, shape) in result.shapes.iter().enumerate() {
            totals.shapes[from + offset] = *shape;
            totals.renders[from + offset] = result.renders[offset];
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
    let kept: Vec<usize> = (0..chars.len())
        .filter(|&class| all.count[class] > 0.0)
        .collect();
    let mut moments = Moments::new(FEATURE_DIM, kept.len());
    moments.second.copy_from_slice(&all.second);
    for (new, &old) in kept.iter().enumerate() {
        moments.count[new] = all.count[old];
        moments.sums[new * FEATURE_DIM..(new + 1) * FEATURE_DIM]
            .copy_from_slice(&all.sums[old * FEATURE_DIM..(old + 1) * FEATURE_DIM]);
    }
    eprintln!(
        "templates: {} samples, {} of {} characters have a template font",
        totals.samples,
        kept.len(),
        chars.len()
    );
    let projection = lda::fit(&moments, FULL_DIM, ridge, threads);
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
    let shapes = kept
        .iter()
        .map(|&class| {
            let renders = totals.renders[class].max(1.0);
            let milli = |value: f64| (value / renders * 1000.0).round() as i16;
            ClassShape {
                height: milli(totals.shapes[class][0]),
                offset: milli(totals.shapes[class][1]),
                width: milli(totals.shapes[class][2]),
            }
        })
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
    }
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
    if !held_out.is_empty() {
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
    Ok(Some(model(
        &chars,
        &everything,
        ridge,
        params,
        threads,
        started,
    )))
}

fn same_file(first: &Path, second: &Path) -> bool {
    match (fs::canonicalize(first), fs::canonicalize(second)) {
        (Ok(first), Ok(second)) => first == second,
        _ => first == second,
    }
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let started = Instant::now();
    let options = Options::from_vars(&|name| std::env::var(name).ok())?;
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
