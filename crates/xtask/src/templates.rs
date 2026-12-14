use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::time::Instant;

use ab_glyph::FontVec;
use corpus::SplitMix64;
use ocrleaf::build::ClassShape;
use ocrleaf::build::FEATURE_DIM;
use ocrleaf::build::FEATURE_NORM;
use ocrleaf::build::Scratch;
use ocrleaf::build::TemplateData;
use ocrleaf::build::extract;
use ocrleaf::build::serialize;

use crate::charset;
use crate::fonts;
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
const FULL_DIM: usize = 160;
const COARSE_DIM: usize = 32;
const DEFAULT_RIDGE: f64 = 0.05;
const MULTIPLIER_SHIFT: u32 = 28;

struct Instance {
    name: String,
    font: FontVec,
}

struct ChunkResult {
    moments: Moments,
    shapes: Vec<[f64; 3]>,
    renders: Vec<f64>,
    samples: usize,
}

fn env_number(name: &str, default: f64) -> f64 {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for part in parts {
        for &byte in *part {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
        hash = (hash ^ 0xFF).wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

fn instances(workspace_root: &Path) -> Result<Vec<Instance>, Box<dyn Error>> {
    let skipped = std::env::var("OCRLEAF_SKIP").unwrap_or_default();
    let skipped: Vec<&str> = skipped.split(',').collect();
    let mut out = Vec::new();
    for (font, bytes) in template_fonts::load_all(workspace_root)? {
        if skipped.contains(&font.entry.name.as_str()) {
            continue;
        }
        if font.weights.is_empty() {
            out.push(Instance {
                name: font.entry.name.clone(),
                font: render::instance(&bytes, None)?,
            });
        }
        for &weight in &font.weights {
            out.push(Instance {
                name: format!("{}-{weight}", font.entry.name),
                font: render::instance(&bytes, Some(weight))?,
            });
        }
    }
    Ok(out)
}

fn accumulate_chunk(chars: &[char], instances: &[Instance]) -> ChunkResult {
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
            for (size_index, &em) in SIZES.iter().enumerate() {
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

fn quantize(values: &[f64], scale: f64) -> Vec<i8> {
    values
        .iter()
        .map(|&value| (value * scale).round().clamp(-127.0, 127.0) as i8)
        .collect()
}

pub fn build(workspace_root: &Path) -> Result<TemplateData, Box<dyn Error>> {
    let started = Instant::now();
    let stride = env_number("OCRLEAF_STRIDE", 1.0) as usize;
    let ridge = env_number("OCRLEAF_RIDGE", DEFAULT_RIDGE);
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
        .filter(|(index, _)| index % stride.max(1) == 0)
        .map(|(_, c)| c)
        .collect();
    let instances = instances(workspace_root)?;
    eprintln!(
        "templates: {} characters, {} font instances, loaded in {:.1}s",
        chars.len(),
        instances.len(),
        started.elapsed().as_secs_f64()
    );

    let per_chunk = chars.len().div_ceil(CHUNKS);
    let ranges: Vec<(usize, usize)> = (0..CHUNKS)
        .map(|k| (k * per_chunk, ((k + 1) * per_chunk).min(chars.len())))
        .filter(|(from, to)| from < to)
        .collect();
    let next = AtomicUsize::new(0);
    let mut results: Vec<Option<ChunkResult>> = (0..ranges.len()).map(|_| None).collect();
    let finished = std::sync::Mutex::new(&mut results);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                loop {
                    let index = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(from, to)) = ranges.get(index) else {
                        break;
                    };
                    let result = accumulate_chunk(&chars[from..to], &instances);
                    if let Ok(mut slots) = finished.lock() {
                        slots[index] = Some(result);
                    }
                }
            });
        }
    });
    eprintln!(
        "templates: rendered in {:.1}s",
        started.elapsed().as_secs_f64()
    );

    let mut all = Moments::new(FEATURE_DIM, chars.len());
    let mut shape_sums = vec![[0f64; 3]; chars.len()];
    let mut render_counts = vec![0f64; chars.len()];
    let mut samples = 0;
    for (result, &(from, _)) in results.into_iter().zip(&ranges) {
        let Some(result) = result else {
            return Err("a chunk produced nothing".into());
        };
        all.merge_at(&result.moments, from);
        for (offset, shape) in result.shapes.iter().enumerate() {
            shape_sums[from + offset] = *shape;
            render_counts[from + offset] = result.renders[offset];
        }
        samples += result.samples;
    }

    let kept: Vec<usize> = (0..chars.len())
        .filter(|&class| all.count[class] > 0.0)
        .collect();
    let mut moments = Moments::new(FEATURE_DIM, kept.len());
    moments.second = all.second;
    for (new, &old) in kept.iter().enumerate() {
        moments.count[new] = all.count[old];
        moments.sums[new * FEATURE_DIM..(new + 1) * FEATURE_DIM]
            .copy_from_slice(&all.sums[old * FEATURE_DIM..(old + 1) * FEATURE_DIM]);
    }
    eprintln!(
        "templates: {samples} samples, {} of {} characters have a template font",
        kept.len(),
        chars.len()
    );

    let projection = lda::fit(&moments, FULL_DIM, ridge, THREADS);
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
            let renders = render_counts[class].max(1.0);
            let milli = |value: f64| (value / renders * 1000.0).round() as i16;
            ClassShape {
                height: milli(shape_sums[class][0]),
                offset: milli(shape_sums[class][1]),
                width: milli(shape_sums[class][2]),
            }
        })
        .collect();
    Ok(TemplateData {
        chars: kept.iter().map(|&class| chars[class]).collect(),
        dim_full: FULL_DIM,
        dim_coarse: COARSE_DIM,
        multiplier: multiplier as i32,
        shift: MULTIPLIER_SHIFT,
        unit_x256: (centroid_scale * 256.0).round() as u32,
        projection: quantize(&projection.matrix, matrix_scale),
        centroids: quantize(&projection.centroids, centroid_scale),
        shapes,
    })
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let started = Instant::now();
    let data = build(workspace_root)?;
    let bytes = serialize(&data);
    let target = std::env::var("OCRLEAF_OUT")
        .map(|path| Path::new(&path).to_path_buf())
        .unwrap_or_else(|_| workspace_root.join(OUTPUT));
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
