use std::collections::BTreeMap;

use corpus::Degradation;
use corpus::EvalCase;
use corpus::Page;
use corpus::TruthChar;
use corpus::cases;
use corpus::pages_dir;

use super::*;
use crate::ALLOCATOR;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::pipeline::binarize;

const SCRIPTS: [&str; 5] = ["hangul", "hanzi", "kana", "latin", "punct"];

struct Prepared {
    bits: BitPage,
    scale: Scale,
    page: Page,
    frame: Frame,
}

fn dpi_of(case: &EvalCase) -> u32 {
    case.profile
        .steps
        .iter()
        .find_map(|step| match step {
            Degradation::Downscale { dpi } => Some(*dpi),
            _ => None,
        })
        .unwrap_or(300)
}

fn find_case(page: &str, profile: &str) -> EvalCase {
    cases()
        .into_iter()
        .find(|case| case.page == page && case.profile.name == profile)
        .unwrap()
}

fn prepare(case: &EvalCase) -> Prepared {
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    let image = &page.image;
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: dpi_of(case),
    };
    let (bits, scale) = binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    let frame = Frame::new((case.skew_degrees() * 1000.0).round() as i32);
    Prepared {
        bits,
        scale,
        page,
        frame,
    }
}

fn region_of(glyph: &TruthChar, prepared: &Prepared) -> InkBox {
    let (fx, fy) = (
        prepared.scale.width as f32 / prepared.scale.input_width as f32,
        prepared.scale.height as f32 / prepared.scale.input_height as f32,
    );
    let r = glyph.rect;
    let (x0, y0, x1, y1) = (r.x0 * fx, r.y0 * fy, r.x1 * fx, r.y1 * fy);
    let (cx, cy) = prepared.frame.to_frame((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let sin = (prepared.frame.sin_q16() as f32 / 65536.0).abs();
    let cos = prepared.frame.cos_q16() as f32 / 65536.0;
    let det = cos * cos - sin * sin;
    let (loose_width, loose_height) = (x1 - x0, y1 - y0);
    let width = (loose_width * cos - loose_height * sin) / det;
    let height = (loose_height * cos - loose_width * sin) / det;
    InkBox {
        x0: (cx - width / 2.0).floor() as i32 - 1,
        y0: (cy - height / 2.0).floor() as i32 - 1,
        x1: (cx + width / 2.0).ceil() as i32 + 1,
        y1: (cy + height / 2.0).ceil() as i32 + 1,
    }
}

fn script_of(c: char) -> &'static str {
    match c as u32 {
        0xAC00..=0xD7A3 => "hangul",
        0x3400..=0x9FFF | 0xF900..=0xFAFF => "hanzi",
        0x3040..=0x30FF => "kana",
        _ if c.is_ascii_alphanumeric() => "latin",
        _ => "punct",
    }
}

#[derive(Default)]
struct Tally {
    total: usize,
    plain: usize,
    context: usize,
}

type Scores = BTreeMap<&'static str, Tally>;

fn score_page(prepared: &Prepared, recognizer: &mut Recognizer, scores: &mut Scores) {
    let truth = &prepared.page.truth;
    let mut start = 0;
    while start < truth.chars.len() {
        let line = truth.chars[start].line;
        let end = truth.chars[start..]
            .iter()
            .position(|glyph| glyph.line != line)
            .map_or(truth.chars.len(), |n| start + n);
        let glyphs = &truth.chars[start..end];
        let recognitions: Vec<Option<Recognition>> = glyphs
            .iter()
            .map(|glyph| {
                recognizer.recognize(&prepared.bits, prepared.frame, region_of(glyph, prepared))
            })
            .collect();
        let present: Vec<Recognition> = recognitions.iter().flatten().copied().collect();
        let context = recognizer.calibrate(&present);
        for (glyph, recognition) in glyphs.iter().zip(&recognitions) {
            let tally = scores.entry(script_of(glyph.ch)).or_default();
            tally.total += 1;
            let Some(recognition) = recognition else {
                continue;
            };
            let templates = recognizer.templates();
            let top = |ranked: Ranked| templates.char_of(ranked.items[0].class as usize);
            tally.plain += usize::from(top(recognizer.rank(recognition, None)) == glyph.ch);
            tally.context +=
                usize::from(top(recognizer.rank(recognition, context.as_ref())) == glyph.ch);
        }
        start = end;
    }
}

fn percent(count: usize, total: usize) -> f64 {
    if total == 0 {
        100.0
    } else {
        100.0 * count as f64 / total as f64
    }
}

fn measure(profile: &str, pages: &[&str]) -> Scores {
    let mut recognizer = Recognizer::new().unwrap();
    let mut scores = Scores::new();
    for page in pages {
        let prepared = prepare(&find_case(page, profile));
        score_page(&prepared, &mut recognizer, &mut scores);
    }
    println!("profile {profile} over {pages:?}");
    for (script, tally) in &scores {
        println!(
            "  {script:7} n={:5} top1 {:6.2}%  with context {:6.2}%",
            tally.total,
            percent(tally.plain, tally.total),
            percent(tally.context, tally.total)
        );
    }
    scores
}

fn at_least(scores: &Scores, script: &str, floor: f64, use_context: bool) {
    let tally = &scores[script];
    let count = if use_context {
        tally.context
    } else {
        tally.plain
    };
    let got = percent(count, tally.total);
    assert!(
        got >= floor,
        "{script}: {got:.2}% is under the floor {floor}%"
    );
}

const ALL_PAGES: [&str; 13] = corpus::PAGES;

#[test]
fn clean_pages_meet_the_floors() {
    let scores = measure("clean", &ALL_PAGES);
    at_least(&scores, "hangul", 95.0, true);
    at_least(&scores, "hanzi", 97.5, true);
    at_least(&scores, "kana", 91.0, true);
    at_least(&scores, "latin", 97.5, true);
    at_least(&scores, "punct", 81.0, true);
}

#[test]
fn scanned_pages_meet_the_floors() {
    let scores = measure("scan", &ALL_PAGES);
    at_least(&scores, "hangul", 95.0, true);
    at_least(&scores, "hanzi", 97.0, true);
    at_least(&scores, "kana", 89.5, true);
    at_least(&scores, "latin", 95.0, true);
    at_least(&scores, "punct", 77.5, true);
}

#[test]
fn scans_at_150_dpi_meet_the_floors() {
    let scores = measure("scan150", &ALL_PAGES);
    at_least(&scores, "hangul", 92.5, true);
    at_least(&scores, "hanzi", 95.5, true);
    at_least(&scores, "kana", 88.0, true);
    at_least(&scores, "latin", 92.5, true);
    at_least(&scores, "punct", 75.5, true);
}

#[test]
fn a_page_rotated_two_degrees_meets_the_floors() {
    let scores = measure("rot2", &ALL_PAGES);
    at_least(&scores, "hangul", 95.5, true);
    at_least(&scores, "hanzi", 97.5, true);
    at_least(&scores, "kana", 89.5, true);
    at_least(&scores, "latin", 96.0, true);
    at_least(&scores, "punct", 80.0, true);
}

fn first_glyph(prepared: &Prepared) -> InkBox {
    region_of(&prepared.page.truth.chars[0], prepared)
}

#[test]
fn the_same_glyph_gives_the_same_ranking_every_time() {
    let prepared = prepare(&find_case("ko-mixed", "scan"));
    let mut first = Recognizer::new().unwrap();
    let mut second = Recognizer::new().unwrap();
    for glyph in prepared.page.truth.chars.iter().take(150) {
        let region = region_of(glyph, &prepared);
        let a = first
            .recognize(&prepared.bits, prepared.frame, region)
            .unwrap();
        let b = second
            .recognize(&prepared.bits, prepared.frame, region)
            .unwrap();
        assert_eq!(a.shortlist, b.shortlist);
        assert_eq!(a.ink, b.ink);
        assert_eq!(first.buffers.feature, second.buffers.feature);
    }
}

#[test]
fn work_grows_linearly_with_the_number_of_glyphs() {
    let prepared = prepare(&find_case("ko-mixed", "clean"));
    let region = first_glyph(&prepared);
    let mut recognizer = Recognizer::new().unwrap();
    let mut work_for = |count: usize| {
        crate::work::take();
        for _ in 0..count {
            recognizer
                .recognize(&prepared.bits, prepared.frame, region)
                .unwrap();
        }
        crate::work::take()
    };
    let (one, four) = (work_for(5), work_for(20));
    assert_eq!(four, one * 4);
}

#[test]
fn recognizing_a_page_adds_under_one_megabyte_of_heap() {
    let prepared = prepare(&find_case("ko-small", "clean"));
    let before = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let mut scores = Scores::new();
    let mut recognizer = Recognizer::new().unwrap();
    score_page(&prepared, &mut recognizer, &mut scores);
    let added = ALLOCATOR.thread_peak() - before;
    println!(
        "heap added by recognizing {} glyphs: {added} bytes",
        prepared.page.truth.chars.len()
    );
    assert!(added < 1 << 20, "{added} bytes");
}

#[test]
fn an_empty_region_recognizes_nothing() {
    let prepared = prepare(&find_case("ko-mixed", "clean"));
    let mut recognizer = Recognizer::new().unwrap();
    let blank = InkBox {
        x0: 5,
        y0: 5,
        x1: 40,
        y1: 40,
    };
    assert!(
        recognizer
            .recognize(&prepared.bits, prepared.frame, blank)
            .is_none()
    );
    let flat = InkBox {
        x0: 5,
        y0: 5,
        x1: 5,
        y1: 40,
    };
    assert!(
        recognizer
            .recognize(&prepared.bits, prepared.frame, flat)
            .is_none()
    );
}

#[test]
fn shortlist_is_sorted_and_the_context_changes_only_the_order() {
    let prepared = prepare(&find_case("en-report", "clean"));
    let mut recognizer = Recognizer::new().unwrap();
    let glyph = &prepared.page.truth.chars[3];
    let recognition = recognizer
        .recognize(&prepared.bits, prepared.frame, region_of(glyph, &prepared))
        .unwrap();
    assert_eq!(recognition.len, SHORTLIST);
    assert!(
        recognition
            .shortlist
            .windows(2)
            .all(|w| w[0].distance <= w[1].distance)
    );
    let plain = recognizer.rank(&recognition, None);
    assert_eq!(plain.len, OUTPUT);
    assert!(
        plain
            .items
            .windows(2)
            .all(|w| w[0].distance <= w[1].distance)
    );
}

#[test]
fn the_embedded_template_file_is_sound() {
    let templates = Recognizer::new().unwrap().templates;
    let mut chars: Vec<char> = templates.chars().chars().collect();
    assert_eq!(chars.len(), templates.classes);
    let before = chars.clone();
    chars.sort();
    chars.dedup();
    assert_eq!(chars, before);
    assert_eq!(templates.dim_coarse, 32);
    assert_eq!(templates.dim_full, 160);
    let mut missing: Vec<char> = Vec::new();
    for page in corpus::PAGES {
        let case = find_case(page, "clean");
        let clean = case.load_clean(&pages_dir()).unwrap();
        for glyph in &clean.truth.chars {
            if templates.class_of(glyph.ch).is_none() && !missing.contains(&glyph.ch) {
                missing.push(glyph.ch);
            }
        }
    }
    assert!(
        missing.is_empty(),
        "characters of the eval pages without a class: {missing:?}"
    );
}

#[test]
fn every_page_reads_well_alone_on_clean_input() {
    for page in ALL_PAGES {
        let scores = measure("clean", &[page]);
        for script in ["hangul", "hanzi"] {
            if scores.get(script).is_some_and(|tally| tally.total >= 100) {
                at_least(&scores, script, 93.0, true);
            }
        }
    }
}

#[test]
#[ignore = "prints the accuracy of every script under every profile, run by hand"]
fn the_full_accuracy_table() {
    for profile in corpus::PROFILES {
        measure(profile.name, &ALL_PAGES);
    }
}

#[test]
#[ignore = "prints the Latin accuracy of every page and the confusions of en-dense, run by hand"]
fn latin_accuracy_per_page_and_confusions() {
    for profile in ["clean", "scan", "scan150", "rot2"] {
        let mut recognizer = Recognizer::new().unwrap();
        for page in ALL_PAGES {
            let mut scores = Scores::new();
            let prepared = prepare(&find_case(page, profile));
            score_page(&prepared, &mut recognizer, &mut scores);
            if let Some(tally) = scores.get("latin") {
                println!(
                    "{profile:8} {page:16} latin n={:5} top1 {:6.2}% context {:6.2}%",
                    tally.total,
                    percent(tally.plain, tally.total),
                    percent(tally.context, tally.total)
                );
            }
        }
    }
    for profile in ["scan", "scan150"] {
        let mut recognizer = Recognizer::new().unwrap();
        let prepared = prepare(&find_case("en-dense", profile));
        let mut confusions: BTreeMap<(char, char), usize> = BTreeMap::new();
        let truth = &prepared.page.truth;
        let mut start = 0;
        while start < truth.chars.len() {
            let line = truth.chars[start].line;
            let end = truth.chars[start..]
                .iter()
                .position(|glyph| glyph.line != line)
                .map_or(truth.chars.len(), |n| start + n);
            let glyphs = &truth.chars[start..end];
            let recognitions: Vec<Option<Recognition>> = glyphs
                .iter()
                .map(|glyph| {
                    recognizer.recognize(
                        &prepared.bits,
                        prepared.frame,
                        region_of(glyph, &prepared),
                    )
                })
                .collect();
            let present: Vec<Recognition> = recognitions.iter().flatten().copied().collect();
            let context = recognizer.calibrate(&present);
            for (glyph, recognition) in glyphs.iter().zip(&recognitions) {
                if !glyph.ch.is_ascii_alphanumeric() {
                    continue;
                }
                let got = recognition.as_ref().map_or('?', |recognition| {
                    let ranked = recognizer.rank(recognition, context.as_ref());
                    recognizer
                        .templates()
                        .char_of(ranked.items[0].class as usize)
                });
                if got != glyph.ch {
                    *confusions.entry((glyph.ch, got)).or_default() += 1;
                }
            }
            start = end;
        }
        let mut list: Vec<_> = confusions.into_iter().collect();
        list.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        println!("confusions on en-dense under {profile}:");
        for ((truth, got), count) in list.iter().take(40) {
            println!("  {truth} -> {got} x{count}");
        }
    }
}
