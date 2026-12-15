use ab_glyph::FontVec;
use corpus::char_error_rate;
use corpus::word_accuracy;
use ocrleaf::build::DecodeParams;
use ocrleaf::build::DecodeProbe;
use ocrleaf::build::ScoredPage;

use crate::lm_sources::Lang;
use crate::render;
use crate::templates::fnv1a;
use crate::tuning;

const PROFILES: [&str; 3] = ["clean", "scan", "scan150"];
const BODY_PTS: [f32; 2] = [8.5, 11.0];
const CJK_CHARS: usize = 700;
const LATIN_CHARS: usize = 1500;
pub const THREADS: usize = 4;
const ROUNDS: usize = 3;
const SCALE: f64 = 1_000_000.0;
const CHAR_SHARE: f64 = 0.8;

pub const REJECTS: [u32; 8] = [3000, 4000, 5000, 6000, 7000, 8000, 10_000, 14_000];
pub const EDGES: [u32; 5] = [0, 100, 200, 400, 800];
pub const INNER_GAPS: [u32; 7] = [0, 100, 400, 1600, 6400, 25_600, 102_400];
pub const WIDES: [u32; 6] = [0, 100, 400, 1600, 6400, 25_600];
pub const JUNKS: [u32; 4] = [0, 500, 1000, 2000];
pub const SCRIPTS: [u32; 9] = [0, 16, 32, 64, 128, 256, 512, 1024, 2048];
pub const UNSEENS: [u32; 7] = [0, 500, 1000, 2000, 4000, 8000, 16_000];
pub const JOINS: [u32; 7] = [0, 250, 500, 1000, 2000, 3000, 4500];
pub const LAMBDAS: [u32; 9] = [0, 16, 32, 48, 64, 96, 128, 192, 256];
pub const SPACE_GAINS: [u32; 7] = [16, 64, 256, 1024, 4096, 16_384, 65_536];

pub struct Material {
    pub lang: Lang,
    pub font_name: String,
    pub font: FontVec,
    pub text: Vec<String>,
}

pub struct TunePage {
    pub name: String,
    pub truth: String,
    pub scored: ScoredPage,
}

pub fn language_of(font: &FontVec) -> Lang {
    let has = |c: char| render::has_glyph(font, c);
    if has('\u{D55C}') {
        Lang::Korean
    } else if has('\u{3042}') {
        Lang::Japanese
    } else if has('\u{8BED}') {
        Lang::Chinese
    } else {
        Lang::English
    }
}

pub fn body_of(material: &Material) -> String {
    let budget = if material.lang == Lang::English {
        LATIN_CHARS
    } else {
        CJK_CHARS
    };
    let joiner = match material.lang {
        Lang::Chinese | Lang::Japanese => "",
        _ => " ",
    };
    let mut body = String::new();
    let mut taken = 0;
    for line in material.text.iter().cycle().take(material.text.len() * 3) {
        let usable: String = line
            .chars()
            .filter(|&c| c == ' ' || render::has_glyph(&material.font, c))
            .collect();
        let usable = usable.trim().to_string();
        if usable.chars().count() < 8 {
            continue;
        }
        taken += usable.chars().count();
        if !body.is_empty() {
            body.push_str(joiner);
        }
        body.push_str(&usable);
        if taken >= budget {
            break;
        }
    }
    body
}

pub fn pages_of(materials: &[Material]) -> Result<Vec<(String, corpus::Page, u32, i32)>, String> {
    let mut found = Vec::new();
    for material in materials {
        let body = body_of(material);
        for body_pt in BODY_PTS {
            let page =
                tuning::compose_page(&material.font_name, &material.font, body.clone(), body_pt)?;
            for profile in PROFILES {
                let seed = fnv1a(&[material.font_name.as_bytes(), profile.as_bytes(), b"decode"]);
                let (degraded, skew, dpi) = tuning::degrade(&page, profile, seed)?;
                debug_assert!(skew.abs() < 1000);
                found.push((
                    format!("{}/{body_pt}pt/{profile}", material.font_name),
                    degraded,
                    dpi,
                    skew,
                ));
            }
        }
    }
    Ok(found)
}

pub fn score_pages(
    templates: &[u8],
    bigrams: &[u8],
    pages: Vec<(String, corpus::Page, u32, i32)>,
    threads: usize,
) -> Result<Vec<TunePage>, String> {
    let queue = std::sync::Mutex::new(pages.into_iter().enumerate().collect::<Vec<_>>());
    let results = std::sync::Mutex::new(Vec::new());
    let failure = std::sync::Mutex::new(None::<String>);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                let mut probe = match DecodeProbe::new(templates, bigrams) {
                    Ok(probe) => probe,
                    Err(error) => {
                        *failure.lock().unwrap() = Some(error);
                        return;
                    }
                };
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some((index, (name, page, dpi, _))) = next else {
                        break;
                    };
                    let image = &page.image;
                    match probe.score(&image.pixels, image.width, image.height, dpi) {
                        Ok(scored) => results.lock().unwrap().push((
                            index,
                            TunePage {
                                name,
                                truth: page.truth.text(),
                                scored,
                            },
                        )),
                        Err(error) => *failure.lock().unwrap() = Some(error),
                    }
                }
            });
        }
    });
    if let Some(error) = failure.into_inner().unwrap() {
        return Err(error);
    }
    let mut all = results.into_inner().unwrap();
    all.sort_by_key(|(index, _)| *index);
    Ok(all.into_iter().map(|(_, page)| page).collect())
}

pub struct Measure {
    pub chars: f64,
    pub words: f64,
}

pub fn measure(
    probe: &mut DecodeProbe,
    pages: &mut [TunePage],
    params: DecodeParams,
    language_model: bool,
) -> Vec<Measure> {
    pages
        .iter_mut()
        .map(|page| {
            let text = probe.decode(&mut page.scored, params, language_model);
            Measure {
                chars: char_error_rate(&page.truth, &text),
                words: word_accuracy(&page.truth, &text),
            }
        })
        .collect()
}

fn objective(
    probe: &mut DecodeProbe,
    pages: &mut [TunePage],
    params: DecodeParams,
    language_model: bool,
) -> u64 {
    let measures = measure(probe, pages, params, language_model);
    let total: f64 = measures
        .iter()
        .map(|m| CHAR_SHARE * m.chars + (1.0 - CHAR_SHARE) * (1.0 - m.words))
        .sum();
    (total / measures.len().max(1) as f64 * SCALE).round() as u64
}

type Setter = fn(&mut DecodeParams, u32);

fn search(
    probe: &mut DecodeProbe,
    pages: &mut [TunePage],
    start: DecodeParams,
    language_model: bool,
    axes: &[(&[u32], Setter)],
) -> DecodeParams {
    let mut best = start;
    let mut best_score = objective(probe, pages, best, language_model);
    for _ in 0..ROUNDS {
        let mut moved = false;
        for (values, set) in axes {
            for &value in *values {
                let mut trial = best;
                set(&mut trial, value);
                if trial == best {
                    continue;
                }
                let score = objective(probe, pages, trial, language_model);
                if score < best_score {
                    best = trial;
                    best_score = score;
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

pub fn tune(probe: &mut DecodeProbe, pages: &mut [TunePage], start: DecodeParams) -> DecodeParams {
    let shape_axes: [(&[u32], Setter); 7] = [
        (&REJECTS, |p, v| p.reject = v),
        (&EDGES, |p, v| p.edge = v),
        (&INNER_GAPS, |p, v| p.inner_gap = v),
        (&WIDES, |p, v| p.wide = v),
        (&JUNKS, |p, v| p.junk = v),
        (&JOINS, |p, v| p.join = v),
        (&SCRIPTS, |p, v| p.script = v),
    ];
    let shaped = search(probe, pages, start, false, &shape_axes);
    let mut weighed = shaped;
    let mut weighed_score = u64::MAX;
    for &lambda in &LAMBDAS {
        for &space_gain in &SPACE_GAINS {
            let trial = DecodeParams {
                lambda,
                space_gain,
                ..shaped
            };
            let score = objective(probe, pages, trial, true);
            if score < weighed_score {
                weighed = trial;
                weighed_score = score;
            }
        }
    }
    let model_axes: [(&[u32], Setter); 8] = [
        (&LAMBDAS, |p, v| p.lambda = v),
        (&SPACE_GAINS, |p, v| p.space_gain = v),
        (&JUNKS, |p, v| p.junk = v),
        (&REJECTS, |p, v| p.reject = v),
        (&EDGES, |p, v| p.edge = v),
        (&JOINS, |p, v| p.join = v),
        (&SCRIPTS, |p, v| p.script = v),
        (&UNSEENS, |p, v| p.unseen = v),
    ];
    search(probe, pages, weighed, true, &model_axes)
}

#[cfg(test)]
#[path = "lm_tuning.test.rs"]
mod tests;
