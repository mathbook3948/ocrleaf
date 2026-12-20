use std::error::Error;
use std::fs;
use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use corpus::Degradation;
use corpus::EvalCase;
use corpus::GrayImage;
use corpus::char_error_rate;
use corpus::word_accuracy;
use ocrleaf::build::Bigrams;
use ocrleaf::build::DecodeParams;
use ocrleaf::build::FLOOR_SCRIPTS;
use ocrleaf::build::GLYPH_FLOORS;
use ocrleaf::build::PageProbe;
use ocrleaf::build::Params;
use ocrleaf::build::Probe;
use ocrleaf::build::ProbeLine;
use ocrleaf::build::Templates;
use ocrleaf::build::bigrams_with_params;
use ocrleaf::build::missed_floors;
use ocrleaf::build::script_of;
use ocrleaf::build::templates_with_params;

use crate::held_out::probe_lines;
use crate::lm;
use crate::pairs;
use crate::templates;

const PROFILES: [&str; 6] = ["clean", "scan", "scan150", "scan100", "photo", "rot5"];
const THREADS: usize = 4;
const ROUNDS: usize = 2;
const SCALE: f64 = 1_000_000.0;
const CHAR_SHARE: f64 = 0.8;
const HEIGHT_WEIGHTS: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];
const OFFSET_WEIGHTS: [u32; 7] = [0, 10, 20, 30, 45, 60, 90];
const WIDTH_WEIGHTS: [u32; 5] = [0, 5, 10, 20, 30];
const TOLERANCES: [u32; 7] = [50, 65, 80, 100, 120, 160, 200];
const RARE_PENALTIES: [u32; 6] = [0, 40, 80, 160, 320, 640];
const EM_STARTS: [u32; 4] = [70, 80, 90, 100];
const EM_STEPS: [u32; 5] = [3, 5, 8, 10, 12];
const CANDIDATES: [u32; 5] = [1, 3, 5, 8, 12];
const LAMBDAS: [u32; 9] = [0, 16, 32, 48, 64, 96, 128, 192, 256];
const REJECTS: [u32; 8] = [3000, 4000, 5000, 6000, 7000, 8000, 10_000, 14_000];
const RELIEFS: [u32; 8] = [0, 20, 40, 50, 60, 70, 80, 100];
const INNER_GAPS: [u32; 7] = [0, 100, 400, 1600, 6400, 25_600, 102_400];
const WIDES: [u32; 6] = [0, 100, 400, 1600, 6400, 25_600];
const SPACE_GAINS: [u32; 7] = [16, 64, 256, 1024, 4096, 16_384, 65_536];
const JUNKS: [u32; 4] = [0, 500, 1000, 2000];
const JOINS: [u32; 7] = [0, 250, 500, 1000, 2000, 3000, 4500];
const SCRIPTS: [u32; 9] = [0, 16, 32, 64, 128, 256, 512, 1024, 2048];
const UNSEENS: [u32; 7] = [0, 500, 1000, 2000, 4000, 8000, 16_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub template: Params,
    pub decode: DecodeParams,
}

type Setter = fn(&mut Weights, u32);

type GlyphLines = Vec<(&'static str, Vec<(ProbeLine, Vec<char>)>)>;

pub struct TunePage {
    pub name: String,
    pub image: GrayImage,
    pub dpi: u32,
    pub truth: String,
}

pub fn axes() -> Vec<(&'static [u32], Setter)> {
    vec![
        (&HEIGHT_WEIGHTS, |w, v| w.template.height_weight = v),
        (&OFFSET_WEIGHTS, |w, v| w.template.offset_weight = v),
        (&WIDTH_WEIGHTS, |w, v| w.template.width_weight = v),
        (&TOLERANCES, |w, v| w.template.tolerance_milli = v),
        (&RARE_PENALTIES, |w, v| w.template.rare_penalty = v),
        (&EM_STARTS, |w, v| w.template.em_start_percent = v),
        (&EM_STEPS, |w, v| w.template.em_step_percent = v),
        (&CANDIDATES, |w, v| w.template.candidates = v),
        (&LAMBDAS, |w, v| w.decode.lambda = v),
        (&REJECTS, |w, v| w.decode.reject = v),
        (&RELIEFS, |w, v| w.decode.relief = v),
        (&INNER_GAPS, |w, v| w.decode.inner_gap = v),
        (&WIDES, |w, v| w.decode.wide = v),
        (&SPACE_GAINS, |w, v| w.decode.space_gain = v),
        (&JUNKS, |w, v| w.decode.junk = v),
        (&JOINS, |w, v| w.decode.join = v),
        (&SCRIPTS, |w, v| w.decode.script = v),
        (&UNSEENS, |w, v| w.decode.unseen = v),
        (&JOINS, |w, v| w.decode.model_join = v),
    ]
}

pub fn dpi_of(case: &EvalCase) -> u32 {
    case.profile
        .steps
        .iter()
        .find_map(|step| match step {
            Degradation::Downscale { dpi } => Some(*dpi),
            _ => None,
        })
        .unwrap_or(300)
}

fn pages() -> Result<Vec<TunePage>, Box<dyn Error>> {
    let dir = corpus::pages_dir();
    let mut out = Vec::new();
    for case in corpus::cases() {
        if case.is_held_out() || !PROFILES.contains(&case.profile.name) {
            continue;
        }
        let page = case.build(&case.load_clean(&dir)?);
        out.push(TunePage {
            name: case.name(),
            dpi: dpi_of(&case),
            truth: page.truth.text(),
            image: page.image,
        });
    }
    Ok(out)
}

fn glyph_lines(probe: &mut Probe) -> Result<GlyphLines, Box<dyn Error>> {
    let dir = corpus::pages_dir();
    let mut found: GlyphLines = GLYPH_FLOORS
        .map(|(profile, _)| (profile, Vec::new()))
        .to_vec();
    for case in corpus::cases() {
        let Some((_, lines)) = found
            .iter_mut()
            .find(|(profile, _)| *profile == case.profile.name)
        else {
            continue;
        };
        if case.is_held_out() {
            continue;
        }
        let page = case.build(&case.load_clean(&dir)?);
        let skew = (case.skew_degrees() * 1000.0).round() as i32;
        lines.extend(probe_lines(probe, &page, dpi_of(&case), skew)?);
    }
    Ok(found)
}

pub fn missed(probe: &mut Probe, params: Params, lines: &GlyphLines) -> Vec<String> {
    probe.set_params(params);
    let mut missed = Vec::new();
    for (profile, lines) in lines {
        let mut counts = [(0, 0); 5];
        for (line, chars) in lines {
            let hits = probe.score(line, chars);
            for (&c, &hit) in chars.iter().zip(&hits.context) {
                let at = FLOOR_SCRIPTS
                    .iter()
                    .position(|&script| script == script_of(c));
                let count = &mut counts[at.unwrap_or(FLOOR_SCRIPTS.len() - 1)];
                count.0 += usize::from(hit);
                count.1 += 1;
            }
        }
        for (script, share, floor) in missed_floors(profile, &counts) {
            missed.push(format!("{profile} {script} {share:.2}% < {floor}%"));
        }
    }
    missed
}

pub fn score(texts: &[(String, String)]) -> u64 {
    let total: f64 = texts
        .iter()
        .map(|(truth, text)| {
            CHAR_SHARE * char_error_rate(truth, text)
                + (1.0 - CHAR_SHARE) * (1.0 - word_accuracy(truth, text))
        })
        .sum();
    (total / texts.len().max(1) as f64 * SCALE).round() as u64
}

fn objective(
    templates: &[u8],
    pairs: &[u8],
    bigrams: &[u8],
    pages: &[TunePage],
    weights: Weights,
) -> Result<u64, String> {
    let next = Mutex::new(0usize);
    let texts = Mutex::new(vec![(String::new(), String::new()); 2 * pages.len()]);
    let failure = Mutex::new(None::<String>);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                let mut probe = match PageProbe::new(templates, pairs, bigrams) {
                    Ok(probe) => probe,
                    Err(error) => {
                        *failure.lock().unwrap() = Some(error);
                        return;
                    }
                };
                probe.set_params(weights.template, weights.decode);
                loop {
                    let at = {
                        let mut next = next.lock().unwrap();
                        let at = *next;
                        *next += 1;
                        at
                    };
                    let Some(page) = pages.get(at / 2) else {
                        break;
                    };
                    let image = &page.image;
                    let language_model = at % 2 == 0;
                    match probe.read(
                        &image.pixels,
                        image.width,
                        image.height,
                        page.dpi,
                        language_model,
                    ) {
                        Ok(text) => texts.lock().unwrap()[at] = (page.truth.clone(), text),
                        Err(error) => {
                            *failure.lock().unwrap() = Some(format!("{}: {error}", page.name));
                            return;
                        }
                    }
                }
            });
        }
    });
    if let Some(error) = failure.into_inner().unwrap() {
        return Err(error);
    }
    Ok(score(&texts.into_inner().unwrap()))
}

pub fn search(
    start: Weights,
    axes: &[(&'static [u32], Setter)],
    rounds: usize,
    objective: &mut dyn FnMut(Weights) -> Result<u64, String>,
) -> Result<(Weights, u64), String> {
    let mut best = start;
    let mut best_score = objective(best)?;
    for _ in 0..rounds {
        let mut moved = false;
        for (values, set) in axes {
            for &value in *values {
                let mut trial = best;
                set(&mut trial, value);
                if trial == best {
                    continue;
                }
                let trial_score = objective(trial)?;
                if trial_score < best_score {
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
    Ok((best, best_score))
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let started = Instant::now();
    let template_path = workspace_root.join(templates::OUTPUT);
    let bigram_path = workspace_root.join(lm::OUTPUT);
    let template_bytes = fs::read(&template_path)?;
    let bigram_bytes = fs::read(&bigram_path)?;
    let pair_bytes = fs::read(workspace_root.join(pairs::OUTPUT))?;
    let parsed = Templates::parse(&template_bytes).map_err(|error| format!("{error:?}"))?;
    let chars = parsed.chars().to_string();
    let bigrams = Bigrams::parse(&bigram_bytes, &chars).map_err(|error| format!("{error:?}"))?;
    let start = Weights {
        template: parsed.params,
        decode: bigrams.params,
    };
    let pages = pages()?;
    let mut probe = Probe::new(&template_bytes)
        .and_then(|probe| probe.with_pairs(&pair_bytes))
        .map_err(|error| format!("{error:?}"))?;
    let lines = glyph_lines(&mut probe)?;
    eprintln!(
        "tune: {} tuning pages of {} built and their glyphs matched in {:.1}s",
        pages.len(),
        PROFILES.join(", "),
        started.elapsed().as_secs_f64()
    );
    let start_missed = missed(&mut probe, start.template, &lines);
    if !start_missed.is_empty() {
        return Err(format!("the starting weights miss the glyph floors: {start_missed:?}").into());
    }
    let mut floors_kept: Vec<(Params, bool)> = vec![(start.template, true)];
    let report_only = std::env::var_os("OCRLEAF_TUNE_REPORT_ONLY").is_some();
    let save = |weights: Weights| -> Result<(), String> {
        let templates_out = templates_with_params(&template_bytes, &weights.template)
            .map_err(|e| format!("{e:?}"))?;
        let bigrams_out = bigrams_with_params(&bigram_bytes, &chars, weights.decode)
            .map_err(|e| format!("{e:?}"))?;
        fs::write(&template_path, templates_out).map_err(|e| e.to_string())?;
        fs::write(&bigram_path, bigrams_out).map_err(|e| e.to_string())
    };
    let mut seen: Vec<(Weights, u64)> = Vec::new();
    let (best, best_score) = search(start, &axes(), ROUNDS, &mut |weights| {
        if let Some(&(_, found)) = seen.iter().find(|(tried, _)| *tried == weights) {
            return Ok(found);
        }
        let mut found = objective(&template_bytes, &pair_bytes, &bigram_bytes, &pages, weights)?;
        let mut better = seen.iter().all(|&(_, earlier)| found < earlier);
        if better {
            let kept = match floors_kept
                .iter()
                .find(|(tried, _)| *tried == weights.template)
            {
                Some(&(_, kept)) => kept,
                None => {
                    let misses = missed(&mut probe, weights.template, &lines);
                    if !misses.is_empty() {
                        eprintln!("tune: score {found} misses the glyph floors: {misses:?}");
                    }
                    floors_kept.push((weights.template, misses.is_empty()));
                    misses.is_empty()
                }
            };
            if !kept {
                found = u64::MAX;
                better = false;
            }
        }
        seen.push((weights, found));
        let evaluations = seen.len();
        eprintln!(
            "tune: {evaluations:4} score {found:7} at {:.0}s for {weights:?}",
            started.elapsed().as_secs_f64()
        );
        if better && evaluations > 1 && !report_only {
            save(weights)?;
        }
        Ok(found)
    })?;
    eprintln!("tune: chose {best:?} with score {best_score}");
    if !report_only {
        eprintln!(
            "tune: the weights are in {} and {}, written each time the score fell, so a stopped run resumes from them",
            template_path.display(),
            bigram_path.display()
        );
    }
    Ok(Vec::new())
}

#[cfg(test)]
#[path = "tune.test.rs"]
mod tests;
