use std::collections::BTreeSet;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;
use std::time::Instant;

use ab_glyph::FontVec;
use corpus::SplitMix64;
use ocrleaf::build::FEATURE_DIM;
use ocrleaf::build::Pair;
use ocrleaf::build::Probe;
use ocrleaf::build::Scratch;
use ocrleaf::build::Templates;
use ocrleaf::build::extract;
use ocrleaf::build::serialize_pairs;

use crate::render;
use crate::render::SIZES;
use crate::render::VARIANTS_PER_SIZE;
use crate::render::Variant;
use crate::template_fonts;
use crate::templates;
use crate::templates::fnv1a;

pub const OUTPUT: &str = "crates/ocrleaf/data/pairs.bin";
const THREADS: usize = 4;
const NEIGHBOURS: usize = 2;
const SHRINK: f64 = 0.3;
const WEIGHT_PEAK: f64 = 127.0;

const HANGUL: (char, char) = ('\u{AC00}', '\u{D7A3}');
const CJK_SYMBOLS_AND_KANA: (char, char) = ('\u{3000}', '\u{30FF}');
const KATAKANA_OFFSET: u32 = 0x60;
const HIRAGANA_WITH_KATAKANA: (char, char) = ('\u{3041}', '\u{3096}');
const VOICED_HIRAGANA: [(char, char); 27] = [
    ('が', 'か'),
    ('ぎ', 'き'),
    ('ぐ', 'く'),
    ('げ', 'け'),
    ('ご', 'こ'),
    ('ざ', 'さ'),
    ('じ', 'し'),
    ('ず', 'す'),
    ('ぜ', 'せ'),
    ('ぞ', 'そ'),
    ('だ', 'た'),
    ('ぢ', 'ち'),
    ('づ', 'つ'),
    ('で', 'て'),
    ('ど', 'と'),
    ('ば', 'は'),
    ('ぱ', 'は'),
    ('び', 'ひ'),
    ('ぴ', 'ひ'),
    ('ぶ', 'ふ'),
    ('ぷ', 'ふ'),
    ('べ', 'へ'),
    ('ぺ', 'へ'),
    ('ぼ', 'ほ'),
    ('ぽ', 'ほ'),
    ('ゔ', 'う'),
    ('ゞ', 'ゝ'),
];
const SMALL_HIRAGANA: [(char, char); 12] = [
    ('ぁ', 'あ'),
    ('ぃ', 'い'),
    ('ぅ', 'う'),
    ('ぇ', 'え'),
    ('ぉ', 'お'),
    ('っ', 'つ'),
    ('ゃ', 'や'),
    ('ゅ', 'ゆ'),
    ('ょ', 'よ'),
    ('ゎ', 'わ'),
    ('ゕ', 'か'),
    ('ゖ', 'け'),
];
const VOICED_KATAKANA_ONLY: [(char, char); 5] = [
    ('ヷ', 'ワ'),
    ('ヸ', 'ヰ'),
    ('ヹ', 'ヱ'),
    ('ヺ', 'ヲ'),
    ('ヾ', 'ヽ'),
];

fn in_scope(c: char) -> bool {
    [HANGUL, CJK_SYMBOLS_AND_KANA]
        .iter()
        .any(|&(first, last)| (first..=last).contains(&c))
}

fn plain_hiragana(c: char) -> char {
    VOICED_HIRAGANA
        .iter()
        .chain(&SMALL_HIRAGANA)
        .find(|&&(marked, _)| marked == c)
        .map_or(c, |&(_, plain)| plain)
}

fn plain_kana(c: char) -> char {
    if let Some(&(_, plain)) = VOICED_KATAKANA_ONLY
        .iter()
        .find(|&&(marked, _)| marked == c)
    {
        return plain;
    }
    let (first, last) = HIRAGANA_WITH_KATAKANA;
    let shift = |c: char, up: bool| {
        let code = u32::from(c);
        char::from_u32(if up {
            code + KATAKANA_OFFSET
        } else {
            code - KATAKANA_OFFSET
        })
        .unwrap_or(c)
    };
    let plain = plain_hiragana(c);
    if plain != c {
        return plain;
    }
    let lowered = shift(c, false);
    if u32::from(c) >= KATAKANA_OFFSET && (first..=last).contains(&lowered) {
        return shift(plain_hiragana(lowered), true);
    }
    c
}

fn kana_variants(first: char, second: char) -> bool {
    first != second && plain_kana(first) == plain_kana(second)
}

struct Sample {
    font: usize,
    values: Vec<f64>,
}

#[derive(Clone)]
struct Moments {
    count: f64,
    sum: Vec<f64>,
    outer: Vec<f64>,
}

impl Moments {
    fn new(dim: usize) -> Self {
        Self {
            count: 0.0,
            sum: vec![0.0; dim],
            outer: vec![0.0; dim * dim],
        }
    }

    fn add(&mut self, values: &[f64]) {
        let dim = self.sum.len();
        self.count += 1.0;
        for (slot, &value) in self.sum.iter_mut().zip(values) {
            *slot += value;
        }
        for i in 0..dim {
            let row = &mut self.outer[i * dim..i * dim + i + 1];
            for (slot, &value) in row.iter_mut().zip(values) {
                *slot += values[i] * value;
            }
        }
    }

    fn without(&self, other: &Moments) -> Moments {
        Moments {
            count: self.count - other.count,
            sum: self
                .sum
                .iter()
                .zip(&other.sum)
                .map(|(a, b)| a - b)
                .collect(),
            outer: self
                .outer
                .iter()
                .zip(&other.outer)
                .map(|(a, b)| a - b)
                .collect(),
        }
    }

    fn mean(&self) -> Vec<f64> {
        self.sum.iter().map(|value| value / self.count).collect()
    }
}

fn solve(matrix: &mut [f64], dim: usize, rhs: &mut [f64]) -> bool {
    for j in 0..dim {
        let mut diagonal = matrix[j * dim + j];
        for k in 0..j {
            diagonal -= matrix[j * dim + k] * matrix[j * dim + k];
        }
        if diagonal <= 0.0 {
            return false;
        }
        let diagonal = diagonal.sqrt();
        matrix[j * dim + j] = diagonal;
        for i in j + 1..dim {
            let mut value = matrix[i * dim + j];
            for k in 0..j {
                value -= matrix[i * dim + k] * matrix[j * dim + k];
            }
            matrix[i * dim + j] = value / diagonal;
        }
    }
    for i in 0..dim {
        let mut value = rhs[i];
        for k in 0..i {
            value -= matrix[i * dim + k] * rhs[k];
        }
        rhs[i] = value / matrix[i * dim + i];
    }
    for i in (0..dim).rev() {
        let mut value = rhs[i];
        for k in i + 1..dim {
            value -= matrix[k * dim + i] * rhs[k];
        }
        rhs[i] = value / matrix[i * dim + i];
    }
    true
}

fn direction(first: &Moments, second: &Moments) -> Option<(Vec<f64>, Vec<f64>, Vec<f64>)> {
    let dim = first.sum.len();
    if first.count < 2.0 || second.count < 2.0 {
        return None;
    }
    let (first_mean, second_mean) = (first.mean(), second.mean());
    let mut scatter = vec![0.0; dim * dim];
    for (moments, mean) in [(first, &first_mean), (second, &second_mean)] {
        for i in 0..dim {
            for j in 0..=i {
                scatter[i * dim + j] +=
                    moments.outer[i * dim + j] - moments.count * mean[i] * mean[j];
            }
        }
    }
    let degrees = first.count + second.count - 2.0;
    for i in 0..dim {
        for j in 0..=i {
            scatter[i * dim + j] /= degrees;
            scatter[j * dim + i] = scatter[i * dim + j];
        }
    }
    let average = (0..dim).map(|i| scatter[i * dim + i]).sum::<f64>() / dim as f64;
    for value in &mut scatter {
        *value *= 1.0 - SHRINK;
    }
    for i in 0..dim {
        scatter[i * dim + i] += SHRINK * average.max(f64::MIN_POSITIVE);
    }
    let mut weights: Vec<f64> = first_mean
        .iter()
        .zip(&second_mean)
        .map(|(a, b)| a - b)
        .collect();
    solve(&mut scatter, dim, &mut weights).then_some((weights, first_mean, second_mean))
}

fn dot(first: &[f64], second: &[f64]) -> f64 {
    first.iter().zip(second).map(|(a, b)| a * b).sum()
}

fn squared(first: &[f64], second: &[f64]) -> f64 {
    first
        .iter()
        .zip(second)
        .map(|(a, b)| (a - b) * (a - b))
        .sum()
}

fn by_font(samples: &[Sample], fonts: usize, dim: usize) -> (Moments, Vec<Moments>) {
    let mut each = vec![Moments::new(dim); fonts];
    let mut all = Moments::new(dim);
    for sample in samples {
        each[sample.font].add(&sample.values);
        all.add(&sample.values);
    }
    (all, each)
}

fn held_out_wins(first: &[Sample], second: &[Sample], fonts: usize, dim: usize) -> (usize, usize) {
    let (first_all, first_each) = by_font(first, fonts, dim);
    let (second_all, second_each) = by_font(second, fonts, dim);
    let (mut pair_right, mut nearest_right) = (0, 0);
    for font in 0..fonts {
        if first_each[font].count == 0.0 && second_each[font].count == 0.0 {
            continue;
        }
        let Some((weights, first_mean, second_mean)) = direction(
            &first_all.without(&first_each[font]),
            &second_all.without(&second_each[font]),
        ) else {
            continue;
        };
        let threshold = (dot(&weights, &first_mean) + dot(&weights, &second_mean)) / 2.0;
        for (samples, is_first) in [(first, true), (second, false)] {
            for sample in samples.iter().filter(|sample| sample.font == font) {
                let by_pair = dot(&weights, &sample.values) > threshold;
                let by_nearest =
                    squared(&sample.values, &first_mean) < squared(&sample.values, &second_mean);
                pair_right += usize::from(by_pair == is_first);
                nearest_right += usize::from(by_nearest == is_first);
            }
        }
    }
    (pair_right, nearest_right)
}

fn quantized(
    first: &[Sample],
    second: &[Sample],
    classes: (u32, u32),
    dim: usize,
    centroids: (&[f64], &[f64]),
) -> Option<Pair> {
    let all = |samples: &[Sample]| {
        let mut moments = Moments::new(dim);
        for sample in samples {
            moments.add(&sample.values);
        }
        moments
    };
    let (first_all, second_all) = (all(first), all(second));
    let (weights, first_mean, second_mean) = direction(&first_all, &second_all)?;
    let peak = weights
        .iter()
        .fold(0.0f64, |peak, weight| peak.max(weight.abs()));
    if peak == 0.0 {
        return None;
    }
    let per_step = WEIGHT_PEAK / peak;
    let weights: Vec<i8> = weights
        .iter()
        .map(|weight| (weight * per_step).round() as i8)
        .collect();
    let threshold: f64 = weights
        .iter()
        .zip(first_mean.iter().zip(&second_mean))
        .map(|(&weight, (a, b))| f64::from(weight) * (a + b) / 2.0)
        .sum();
    let (mut distance_gaps, mut margins) = (0.0, 0.0);
    for sample in first.iter().chain(second) {
        let gap = squared(&sample.values, centroids.1) - squared(&sample.values, centroids.0);
        let margin: f64 = weights
            .iter()
            .zip(&sample.values)
            .map(|(&weight, value)| f64::from(weight) * value)
            .sum::<f64>()
            - threshold;
        distance_gaps += gap.abs();
        margins += margin.abs();
    }
    if margins == 0.0 {
        return None;
    }
    let scale = distance_gaps / margins * f64::from(1u32 << 16);
    Some(Pair {
        first: classes.0,
        second: classes.1,
        threshold: threshold.round() as i32,
        scale: scale.round().min(f64::from(u32::MAX)) as u32,
        weights,
    })
}

fn parallel<T: Send>(count: usize, work: &(dyn Fn(usize) -> T + Sync)) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let slots: Mutex<Vec<Option<T>>> = Mutex::new((0..count).map(|_| None).collect());
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                loop {
                    let at = next.fetch_add(1, Ordering::SeqCst);
                    if at >= count {
                        break;
                    }
                    let found = work(at);
                    slots.lock().unwrap()[at] = Some(found);
                }
            });
        }
    });
    slots
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|slot| slot.unwrap())
        .collect()
}

fn neighbour_pairs(templates: &Templates, scope: &[usize]) -> Vec<(u32, u32)> {
    let centroid = |class: usize| -> Vec<i32> {
        templates
            .coarse(class)
            .iter()
            .chain(templates.fine(class))
            .map(|&byte| i32::from(byte as i8))
            .collect()
    };
    let centroids: Vec<Vec<i32>> = scope.iter().map(|&class| centroid(class)).collect();
    let nearest = parallel(scope.len(), &|at| {
        let mut found: Vec<(i64, usize)> = centroids
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != at)
            .map(|(other, row)| {
                let distance = row
                    .iter()
                    .zip(&centroids[at])
                    .map(|(a, b)| i64::from(a - b).pow(2))
                    .sum();
                (distance, other)
            })
            .collect();
        found.sort_unstable();
        found.truncate(NEIGHBOURS);
        found
            .into_iter()
            .map(|(_, other)| scope[other])
            .collect::<Vec<usize>>()
    });
    let mut pairs = BTreeSet::new();
    for (at, others) in nearest.iter().enumerate() {
        for &other in others {
            let class = scope[at];
            pairs.insert((class.min(other) as u32, class.max(other) as u32));
        }
    }
    pairs.into_iter().collect()
}

fn render_samples(
    template_bytes: &[u8],
    fonts: &[(String, FontVec)],
    chars: &[char],
) -> Result<Vec<Vec<Sample>>, String> {
    let rendered = parallel(chars.len(), &|at| {
        let c = chars[at];
        let mut probe = Probe::new(template_bytes).map_err(|error| format!("{error:?}"))?;
        let mut scratch = Scratch::new();
        let mut feature = [0i16; FEATURE_DIM];
        let mut samples = Vec::new();
        for (font, (name, face)) in fonts.iter().enumerate() {
            if !render::has_glyph(face, c) {
                continue;
            }
            for (size_index, &em) in SIZES.iter().enumerate() {
                let base = fnv1a(&[
                    name.as_bytes(),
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
                    let Some(glyph) = render::render(face, c, em, &variant) else {
                        continue;
                    };
                    extract(
                        &glyph.ink,
                        glyph.width,
                        glyph.height,
                        &mut scratch,
                        &mut feature,
                    );
                    let values = probe.project(&feature).into_iter().map(f64::from).collect();
                    samples.push(Sample { font, values });
                }
            }
        }
        Ok(samples)
    });
    rendered.into_iter().collect()
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let started = Instant::now();
    let template_bytes = fs::read(workspace_root.join(templates::OUTPUT))?;
    let parsed = Templates::parse(&template_bytes).map_err(|error| format!("{error:?}"))?;
    let dim = parsed.dim_full;
    let scope: Vec<usize> = (0..parsed.classes)
        .filter(|&class| in_scope(parsed.char_of(class)))
        .collect();
    let candidates: Vec<(u32, u32)> = neighbour_pairs(&parsed, &scope)
        .into_iter()
        .filter(|&(first, second)| {
            !kana_variants(
                parsed.char_of(first as usize),
                parsed.char_of(second as usize),
            )
        })
        .collect();
    let mut fonts = Vec::new();
    for (font, bytes) in template_fonts::load_all(workspace_root)? {
        if font.weights.is_empty() {
            fonts.push((font.entry.name.clone(), render::instance(&bytes, None)?));
        }
        for &weight in &font.weights {
            fonts.push((
                format!("{}-{weight}", font.entry.name),
                render::instance(&bytes, Some(weight))?,
            ));
        }
    }
    eprintln!(
        "pairs: {} candidate pairs over {} classes, {} font instances, in {:.1}s",
        candidates.len(),
        scope.len(),
        fonts.len(),
        started.elapsed().as_secs_f64()
    );
    let classes: Vec<usize> = candidates
        .iter()
        .flat_map(|&(first, second)| [first as usize, second as usize])
        .collect::<BTreeSet<usize>>()
        .into_iter()
        .collect();
    let chars: Vec<char> = classes.iter().map(|&class| parsed.char_of(class)).collect();
    let samples = render_samples(&template_bytes, &fonts, &chars)?;
    eprintln!(
        "pairs: {} samples rendered in {:.1}s",
        samples.iter().map(Vec::len).sum::<usize>(),
        started.elapsed().as_secs_f64()
    );
    let of = |class: u32| &samples[classes.binary_search(&(class as usize)).unwrap()];
    let centroid = |class: u32| -> Vec<f64> {
        parsed
            .coarse(class as usize)
            .iter()
            .chain(parsed.fine(class as usize))
            .map(|&byte| f64::from(byte as i8))
            .collect()
    };
    let judged = parallel(candidates.len(), &|at| {
        let (first, second) = candidates[at];
        let (pair_right, nearest_right) = held_out_wins(of(first), of(second), fonts.len(), dim);
        if pair_right <= nearest_right {
            return None;
        }
        quantized(
            of(first),
            of(second),
            (first, second),
            dim,
            (&centroid(first), &centroid(second)),
        )
    });
    let pairs: Vec<Pair> = judged.into_iter().flatten().collect();
    let bytes = serialize_pairs(&pairs, &parsed);
    Probe::new(&template_bytes)
        .and_then(|probe| probe.with_pairs(&bytes))
        .map_err(|error| format!("the built file does not parse: {error:?}"))?;
    fs::write(workspace_root.join(OUTPUT), &bytes)?;
    eprintln!(
        "pairs: kept {} of {} pairs, wrote {} bytes in {:.1}s",
        pairs.len(),
        candidates.len(),
        bytes.len(),
        started.elapsed().as_secs_f64()
    );
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "pairs.test.rs"]
mod tests;
