use ab_glyph::FontVec;
use corpus::SplitMix64;
use ocrleaf::build::FEATURE_DIM;
use ocrleaf::build::FEATURE_NORM;
use ocrleaf::build::Harvester;
use ocrleaf::build::Probe;

use crate::held_out::compose_page;
use crate::held_out::degrade;
use crate::lda::Moments;
use crate::render;
use crate::templates::fnv1a;
use crate::templates::slot_of;

pub const POINT_SIZES: [f32; 4] = [7.0, 8.0, 9.5, 11.0];
pub const PROFILES: [&str; 4] = ["clean", "scan", "scan150", "rot2"];
pub const REPEATS: usize = 4;
pub const LAST_CHAR: char = '\u{33FF}';
const KANA: std::ops::RangeInclusive<char> = '\u{3040}'..='\u{30FF}';
const MIN_WORD: u32 = 3;
const WORD_SPREAD: u32 = 6;

#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub point_sizes: Vec<f32>,
    pub repeats: usize,
    pub kana: bool,
}

impl Design {
    pub fn committed() -> Self {
        Self {
            point_sizes: POINT_SIZES.to_vec(),
            repeats: REPEATS,
            kana: true,
        }
    }
}

fn shuffled_text(letters: &[char], seed: u64, repeats: usize) -> String {
    let mut rng = SplitMix64::new(seed);
    let mut pool: Vec<char> = Vec::with_capacity(letters.len() * repeats);
    for _ in 0..repeats {
        pool.extend_from_slice(letters);
    }
    for index in (1..pool.len()).rev() {
        pool.swap(index, rng.below(index as u32 + 1) as usize);
    }
    let mut out = String::with_capacity(pool.len() * 2);
    let mut left = 0;
    for letter in pool {
        if left == 0 {
            out.push(' ');
            left = MIN_WORD + rng.below(WORD_SPREAD);
        }
        out.push(letter);
        left -= 1;
    }
    out.trim().to_string()
}

pub fn from_font(
    name: &str,
    font: &FontVec,
    serif: bool,
    chars: &[char],
    design: &Design,
    moments: &mut Moments,
) -> Result<usize, String> {
    let letters: Vec<char> = chars
        .iter()
        .copied()
        .filter(|&c| {
            c <= LAST_CHAR && (design.kana || !KANA.contains(&c)) && render::has_glyph(font, c)
        })
        .collect();
    if letters.is_empty() {
        return Ok(0);
    }
    let mut harvester = Harvester::new();
    let mut vector = vec![0f64; FEATURE_DIM];
    let mut samples = 0;
    for &body_pt in &design.point_sizes {
        let seed = fnv1a(&[name.as_bytes(), b"harvest", &body_pt.to_le_bytes()]);
        let page = compose_page(
            name,
            font,
            shuffled_text(&letters, seed, design.repeats),
            body_pt,
        )?;
        for profile in PROFILES {
            let (degraded, skew, dpi) =
                degrade(&page, profile, seed ^ fnv1a(&[profile.as_bytes()]))?;
            let image = &degraded.image;
            let bits = Probe::page(&image.pixels, image.width, image.height, dpi, skew)?;
            for glyph in &degraded.truth.chars {
                let Ok(class) = chars.binary_search(&glyph.ch) else {
                    continue;
                };
                let rect = [glyph.rect.x0, glyph.rect.y0, glyph.rect.x1, glyph.rect.y1];
                let Some(feature) = harvester.feature(&bits, rect) else {
                    continue;
                };
                for (slot, &value) in vector.iter_mut().zip(feature.iter()) {
                    *slot = f64::from(value) / FEATURE_NORM as f64;
                }
                moments.add(slot_of(glyph.ch, class, serif), &vector);
                samples += 1;
            }
        }
    }
    Ok(samples)
}

#[cfg(test)]
#[path = "harvest.test.rs"]
mod tests;
