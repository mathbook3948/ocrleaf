use ab_glyph::FontVec;
use corpus::Degradation;
use corpus::PROFILES;
use corpus::Page;
use corpus::SplitMix64;
use ocrleaf::build::Params;
use ocrleaf::build::Probe;
use ocrleaf::build::ProbeLine;

use crate::layout::Block;
use crate::layout::Fonts;
use crate::layout::PageSpec;
use crate::layout::compose;
use crate::render;
use crate::templates::fnv1a;

pub const BODY_PTS: [f32; 2] = [8.5, 11.0];
const DPI: u32 = 300;
const PROFILE_NAMES: [&str; 3] = ["clean", "scan", "scan150"];
const CJK_BUDGET: usize = 1000;
const LATIN_BUDGET: usize = 1800;
const ROUNDS: usize = 3;
const MIN_POOL: usize = 50;
const ASCII_PUNCT: &str = ",.;:()-/%!?";
const CJK_PUNCT: &str = "，。、；：（）！？\u{300C}\u{300D}\u{300E}\u{300F}";
const RARE: &str = "０１２３４５６７８９ＡＢＣａｂｃ\u{30FB}．";
const LETTER_ORDER: &str = "etaoinshrdlcumwfgypbvkjxqz";

pub const HEIGHT_WEIGHTS: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];
pub const OFFSET_WEIGHTS: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];
pub const WIDTH_WEIGHTS: [u32; 5] = [0, 5, 10, 20, 30];
pub const TOLERANCES: [u32; 7] = [50, 65, 80, 100, 120, 160, 200];
pub const RARE_PENALTIES: [u32; 6] = [0, 40, 80, 160, 320, 640];
pub const EM_STARTS: [u32; 4] = [70, 80, 90, 100];
pub const EM_STEPS: [u32; 5] = [3, 5, 8, 10, 12];
pub const CANDIDATES: [u32; 5] = [1, 3, 5, 8, 12];

#[derive(Default)]
pub struct Pools {
    pub hangul: Vec<char>,
    pub hanzi: Vec<char>,
    pub kana: Vec<char>,
    pub latin: Vec<char>,
    pub digits: Vec<char>,
    pub ascii_punct: Vec<char>,
    pub cjk_punct: Vec<char>,
    pub rare: Vec<char>,
}

pub struct Group {
    pub name: String,
    lines: Vec<(ProbeLine, Vec<char>)>,
}

pub struct Tuned {
    pub params: Params,
    pub report: Vec<String>,
}

pub fn pools(classes: &[char], has_glyph: &dyn Fn(char) -> bool) -> Pools {
    let usable = |c: char| classes.binary_search(&c).is_ok() && has_glyph(c);
    let from_text = |text: &str| -> Vec<char> { text.chars().filter(|&c| usable(c)).collect() };
    let from_ranges = |ranges: &[(u32, u32)]| -> Vec<char> {
        ranges
            .iter()
            .flat_map(|&(first, last)| first..=last)
            .filter_map(char::from_u32)
            .filter(|&c| usable(c))
            .collect()
    };
    Pools {
        hangul: from_ranges(&[(0xAC00, 0xD7A3)]),
        hanzi: from_ranges(&[(0x4E00, 0x9FFF), (0x3400, 0x4DBF), (0xF900, 0xFAFF)]),
        kana: from_ranges(&[(0x3041, 0x3096), (0x30A1, 0x30FA), (0x30FC, 0x30FC)]),
        latin: from_ranges(&[(0x41, 0x5A), (0x61, 0x7A)]),
        digits: from_ranges(&[(0x30, 0x39)]),
        ascii_punct: from_text(ASCII_PUNCT),
        cjk_punct: from_text(CJK_PUNCT),
        rare: from_text(RARE),
    }
}

fn pick(pool: &[char], rng: &mut SplitMix64) -> char {
    pool[rng.below(pool.len() as u32) as usize]
}

fn word(pools: &Pools, rng: &mut SplitMix64, out: &mut Vec<char>) {
    let length = 2 + rng.below(7) as usize;
    let capital = rng.below(5) == 0;
    for index in 0..length {
        let skewed = (rng.below(26) * rng.below(26) / 26) as usize;
        let wanted = LETTER_ORDER.chars().nth(skewed).unwrap_or('e');
        let mut letter = if pools.latin.contains(&wanted) {
            wanted
        } else {
            pick(&pools.latin, rng)
        };
        if capital && index == 0 {
            letter = letter.to_ascii_uppercase();
        }
        out.push(letter);
    }
}

pub fn text(pools: &Pools, rng: &mut SplitMix64, budget: usize) -> String {
    let mut scripts: Vec<&[char]> = Vec::new();
    for pool in [&pools.hangul, &pools.hanzi, &pools.kana] {
        if pool.len() >= MIN_POOL {
            scripts.push(pool);
        }
    }
    let can_word = pools.latin.len() >= MIN_POOL / 2;
    let mut out: Vec<char> = Vec::new();
    let mut inked = 0;
    while inked < budget && (can_word || !scripts.is_empty()) {
        let before = out.len();
        let roll = rng.below(100);
        let cjk = !scripts.is_empty();
        if cjk && roll < 60 {
            let run = 2 + rng.below(5);
            for _ in 0..run {
                let pool = scripts[rng.below(scripts.len() as u32) as usize];
                out.push(pick(pool, rng));
            }
        } else if can_word && (roll < 72 || !cjk && roll < 70) {
            word(pools, rng, &mut out);
            if rng.below(10) < 7 {
                out.push(' ');
            }
        } else if !pools.digits.is_empty() && roll < 80 {
            for _ in 0..1 + rng.below(5) {
                out.push(pick(&pools.digits, rng));
            }
            if rng.below(2) == 0 {
                out.push(' ');
            }
        } else if roll < 92 {
            let pool = if cjk && !pools.cjk_punct.is_empty() && rng.below(2) == 0 {
                &pools.cjk_punct
            } else {
                &pools.ascii_punct
            };
            if !pool.is_empty() {
                out.push(pick(pool, rng));
            }
            if rng.below(3) == 0 {
                out.push(' ');
            }
        } else if roll < 98 {
            out.push(' ');
        } else if cjk && !pools.rare.is_empty() {
            out.push(pick(&pools.rare, rng));
        }
        inked += out[before..].iter().filter(|&&c| c != ' ').count();
    }
    out.into_iter().collect::<String>().trim().to_string()
}

pub fn compose_page(
    name: &str,
    font: &FontVec,
    body: String,
    body_pt: f32,
) -> Result<Page, String> {
    let font_name: &'static str = Box::leak(name.to_string().into_boxed_str());
    let paragraph: &'static str = Box::leak(body.into_boxed_str());
    let blocks: &'static [Block] = Box::leak(vec![Block::Paragraph(paragraph)].into_boxed_slice());
    let columns: &'static [&'static [Block]] = Box::leak(vec![blocks].into_boxed_slice());
    let spec = PageSpec {
        name: font_name,
        font: font_name,
        title_font: font_name,
        body_pt,
        header: &[],
        columns,
    };
    let page = compose(&spec, &Fonts::borrowing(name, font))?;
    Ok(page)
}

fn page_for(
    name: &str,
    font: &FontVec,
    pools: &Pools,
    cjk: bool,
    body_pt: f32,
) -> Result<Page, String> {
    let seed = fnv1a(&[name.as_bytes(), b"validation", &body_pt.to_le_bytes()]);
    let mut rng = SplitMix64::new(seed);
    let body = text(pools, &mut rng, if cjk { CJK_BUDGET } else { LATIN_BUDGET });
    compose_page(name, font, body, body_pt)
}

pub fn degrade(page: &Page, profile: &str, seed: u64) -> (Page, i32, u32) {
    let steps = PROFILES
        .iter()
        .find(|candidate| candidate.name == profile)
        .map_or(&[][..], |candidate| candidate.steps);
    let mut current = page.clone();
    let mut skew = 0.0f32;
    let mut dpi = DPI;
    for (index, step) in steps.iter().enumerate() {
        match step {
            Degradation::Rotate { degrees } => skew += degrees,
            Degradation::Downscale { dpi: target } => dpi = *target,
            _ => {}
        }
        current = step.apply(&current, seed.wrapping_add(index as u64));
    }
    (current, (skew * 1000.0).round() as i32, dpi)
}

pub fn groups(
    held_out: Vec<(String, FontVec)>,
    classes: &[char],
    probe: &mut Probe,
) -> Result<Vec<Group>, String> {
    let mut found = Vec::new();
    for (name, font) in held_out {
        let pools = pools(classes, &|c| render::has_glyph(&font, c));
        let cjk = [&pools.hangul, &pools.hanzi, &pools.kana]
            .iter()
            .any(|pool| pool.len() >= MIN_POOL);
        for body_pt in BODY_PTS {
            let page = page_for(&name, &font, &pools, cjk, body_pt)?;
            for profile in PROFILE_NAMES {
                let seed = fnv1a(&[name.as_bytes(), profile.as_bytes()]);
                let (degraded, skew, dpi) = degrade(&page, profile, seed);
                let image = &degraded.image;
                let bits = Probe::page(&image.pixels, image.width, image.height, dpi, skew)?;
                let mut lines = Vec::new();
                let truth = &degraded.truth.chars;
                let mut start = 0;
                while start < truth.len() {
                    let line = truth[start].line;
                    let end = truth[start..]
                        .iter()
                        .position(|glyph| glyph.line != line)
                        .map_or(truth.len(), |n| start + n);
                    let boxes: Vec<[f32; 4]> = truth[start..end]
                        .iter()
                        .map(|glyph| [glyph.rect.x0, glyph.rect.y0, glyph.rect.x1, glyph.rect.y1])
                        .collect();
                    let chars: Vec<char> = truth[start..end].iter().map(|glyph| glyph.ch).collect();
                    lines.push((probe.recognize_line(&bits, &boxes), chars));
                    start = end;
                }
                found.push(Group {
                    name: format!("{name}/{body_pt}pt/{profile}"),
                    lines,
                });
            }
        }
    }
    Ok(found)
}

pub fn accuracy(probe: &mut Probe, params: Params, group: &Group) -> (usize, usize, usize) {
    probe.set_params(params);
    let (mut total, mut plain, mut context) = (0, 0, 0);
    for (line, chars) in &group.lines {
        let hits = probe.score(line, chars);
        total += chars.len();
        plain += hits.plain.iter().filter(|&&hit| hit).count();
        context += hits.context.iter().filter(|&&hit| hit).count();
    }
    (total, plain, context)
}

fn objective(probe: &mut Probe, params: Params, groups: &[Group]) -> u64 {
    groups
        .iter()
        .map(|group| {
            let (total, _, context) = accuracy(probe, params, group);
            context as u64 * 100_000 / total.max(1) as u64
        })
        .sum()
}

pub fn coordinate_search(start: Params, score: &mut dyn FnMut(Params) -> u64) -> Params {
    type Setter = fn(&mut Params, u32);
    let axes: [(&[u32], Setter); 8] = [
        (&TOLERANCES, |p, v| p.tolerance_milli = v),
        (&HEIGHT_WEIGHTS, |p, v| p.height_weight = v),
        (&OFFSET_WEIGHTS, |p, v| p.offset_weight = v),
        (&WIDTH_WEIGHTS, |p, v| p.width_weight = v),
        (&RARE_PENALTIES, |p, v| p.rare_penalty = v),
        (&EM_STARTS, |p, v| p.em_start_percent = v),
        (&EM_STEPS, |p, v| p.em_step_percent = v),
        (&CANDIDATES, |p, v| p.candidates = v),
    ];
    let mut best = start;
    let mut best_score = score(best);
    for _ in 0..ROUNDS {
        let mut moved = false;
        for (values, set) in &axes {
            for &value in *values {
                let mut trial = best;
                set(&mut trial, value);
                if trial == best {
                    continue;
                }
                let trial_score = score(trial);
                if trial_score > best_score {
                    best = trial;
                    best_score = trial_score;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    best
}

pub fn tune(probe: &mut Probe, groups: &[Group]) -> Tuned {
    let start = Params::default();
    let params = coordinate_search(start, &mut |candidate| objective(probe, candidate, groups));
    let mut report = Vec::new();
    for group in groups {
        let (total, plain_start, context_start) = accuracy(probe, start, group);
        let (_, plain_end, context_end) = accuracy(probe, params, group);
        let percent = |count: usize| 100.0 * count as f64 / total.max(1) as f64;
        report.push(format!(
            "{:28} n={total:5} plain {:6.2}% -> {:6.2}%  context {:6.2}% -> {:6.2}%",
            group.name,
            percent(plain_start),
            percent(plain_end),
            percent(context_start),
            percent(context_end)
        ));
    }
    Tuned { params, report }
}

#[cfg(test)]
#[path = "tuning.test.rs"]
mod tests;
