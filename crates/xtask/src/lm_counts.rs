use std::collections::HashMap;

use ocrleaf::build::BigramData;
use ocrleaf::build::DecodeParams;

pub const TABLE_BITS: u32 = 21;
pub const STEP: u32 = 12;
const DISCOUNT: f64 = 0.75;
const MAX_STEPS: f64 = 15.0;
const MIN_COUNT: u64 = 2;
const MAX_LOAD_PERCENT: usize = 55;
const UNIGRAM_SMOOTHING: f64 = 0.5;
const UNSEEN: u8 = 255;

type Ranked<'a> = (&'a (u32, u32), &'a (f64, u64));

#[derive(Debug)]
pub struct Counts {
    pub classes: usize,
    unigrams: Vec<f64>,
    sightings: Vec<u64>,
    pairs: HashMap<(u32, u32), (f64, u64)>,
}

impl Counts {
    pub fn new(classes: usize) -> Self {
        Self {
            classes,
            unigrams: vec![0.0; classes + 1],
            sightings: vec![0; classes + 1],
            pairs: HashMap::new(),
        }
    }

    pub fn add_line(
        &mut self,
        line: &str,
        class_of: &dyn Fn(char) -> Option<u32>,
        at_home: &dyn Fn(char) -> bool,
        weight: f64,
    ) {
        let space = self.classes as u32;
        let mut previous = Some(space);
        for c in line.chars().chain(std::iter::once(' ')) {
            let token = if c == ' ' { Some(space) } else { class_of(c) };
            let sighted = u64::from(c == ' ' || at_home(c));
            match (previous, token) {
                (Some(first), Some(second)) => {
                    self.unigrams[second as usize] += weight;
                    self.sightings[second as usize] += sighted;
                    let entry = self.pairs.entry((first, second)).or_insert((0.0, 0));
                    entry.0 += weight;
                    entry.1 += 1;
                }
                (None, Some(_)) => {
                    if let Some(second) = token {
                        self.unigrams[second as usize] += weight;
                        self.sightings[second as usize] += sighted;
                    }
                }
                _ => {}
            }
            previous = token;
        }
    }

    pub fn pair_count(&self) -> usize {
        self.pairs.len()
    }

    pub fn build(&self, chars: String, params: DecodeParams) -> BigramData {
        let total: f64 = self.unigrams.iter().sum();
        let floor = UNIGRAM_SMOOTHING;
        let denominator = total + floor * self.unigrams.len() as f64;
        let unigrams: Vec<u8> = self
            .unigrams
            .iter()
            .zip(&self.sightings)
            .map(|(&count, &sightings)| {
                if sightings < MIN_COUNT {
                    return UNSEEN;
                }
                let bits = -((count + floor) / denominator).log2();
                (bits * 16.0).round().clamp(1.0, f64::from(UNSEEN - 1)) as u8
            })
            .collect();
        let mut left = vec![0.0f64; self.unigrams.len()];
        for (&(first, _), &(weight, _)) in &self.pairs {
            left[first as usize] += weight;
        }
        let mut ranked: Vec<Ranked<'_>> = self
            .pairs
            .iter()
            .filter(|(_, value)| value.1 >= MIN_COUNT)
            .collect();
        ranked.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(b.0)));
        ranked.truncate((1usize << TABLE_BITS) * MAX_LOAD_PERCENT / 100);
        let mut kept = vec![0.0f64; self.unigrams.len()];
        let mut entries = Vec::new();
        let mut beyond = Vec::new();
        for (&(first, second), &(weight, raw)) in ranked {
            let discounted = weight - DISCOUNT * weight / raw as f64;
            let probability = discounted / left[first as usize];
            let sixteenths = -probability.log2() * 16.0;
            let steps = (sixteenths / f64::from(STEP)).round().max(1.0);
            if steps > MAX_STEPS {
                beyond.push((first, second, probability, sixteenths));
            } else {
                kept[first as usize] += probability;
                entries.push((first, second, steps as u8));
            }
        }
        let told = backoffs_of(&kept);
        for (first, second, probability, sixteenths) in beyond {
            let fallen = f64::from(told[first as usize]) + f64::from(unigrams[second as usize]);
            let capped = MAX_STEPS * f64::from(STEP);
            if (capped - sixteenths).abs() <= (fallen - sixteenths).abs() {
                kept[first as usize] += probability;
                entries.push((first, second, MAX_STEPS as u8));
            }
        }
        let backoffs = backoffs_of(&kept);
        BigramData {
            chars,
            bits: TABLE_BITS,
            step: STEP,
            params,
            unigrams,
            backoffs,
            entries,
        }
    }
}

fn backoffs_of(kept: &[f64]) -> Vec<u8> {
    kept.iter()
        .map(|&seen| {
            let rest = (1.0 - seen).max(1.0 / 256.0);
            (-rest.log2() * 16.0).round().clamp(0.0, 255.0) as u8
        })
        .collect()
}

#[cfg(test)]
#[path = "lm_counts.test.rs"]
mod tests;
