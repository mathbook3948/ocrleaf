use std::collections::BTreeMap;

use corpus::EvalCase;
use corpus::Page;
use corpus::TruthChar;
use corpus::dpi_of;
use corpus::find_case;
use corpus::pages_dir;
use corpus::tuning_pages;

use super::*;
use crate::ALLOCATOR;
use crate::floors::FLOOR_SCRIPTS;
use crate::floors::GLYPH_FLOORS;
use crate::floors::missed_floors;
use crate::floors::script_of;
use crate::input::PageSpec;
use crate::input::Scale;
use crate::pipeline::binarize;

struct Prepared {
    bits: BitPage,
    scale: Scale,
    page: Page,
    frame: Frame,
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

fn assert_floors(profile: &str) {
    let scores = measure(profile, &tuning_pages());
    let counts = FLOOR_SCRIPTS.map(|script| {
        scores
            .get(script)
            .map_or((0, 0), |tally| (tally.context, tally.total))
    });
    let missed = missed_floors(profile, &counts);
    assert!(missed.is_empty(), "{profile}: {missed:?}");
}

#[test]
fn every_profile_with_floors_is_tested() {
    let tested = ["clean", "scan", "scan150", "rot2"];
    assert_eq!(GLYPH_FLOORS.map(|(profile, _)| profile), tested);
}

#[test]
fn clean_pages_meet_the_floors() {
    assert_floors("clean");
}

#[test]
fn scanned_pages_meet_the_floors() {
    assert_floors("scan");
}

#[test]
fn scans_at_150_dpi_meet_the_floors() {
    assert_floors("scan150");
}

#[test]
fn a_page_rotated_two_degrees_meets_the_floors() {
    assert_floors("rot2");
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

const REAL: &[u8] = include_bytes!("../data/templates.bin");

fn run_on_a_sample_glyph(bytes: &[u8], prepared: &Prepared) -> bool {
    let Ok(mut recognizer) = Recognizer::from_bytes(bytes) else {
        return false;
    };
    let glyph = &prepared.page.truth.chars[3];
    let recognition = recognizer
        .recognize(&prepared.bits, prepared.frame, region_of(glyph, prepared))
        .unwrap();
    let context = recognizer.calibrate(&[recognition]);
    recognizer.rank(&recognition, None);
    recognizer.rank(&recognition, context.as_ref());
    true
}

fn set_field(bytes: &mut [u8], slot: usize, value: u32) {
    bytes[8 + 4 * slot..12 + 4 * slot].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn the_extremes_of_every_accepted_range_run_without_overflow() {
    use crate::template_file::*;
    let prepared = prepare(&find_case("en-report", "clean"));
    let extremes: [(usize, [u32; 2]); 9] = [
        (5, [1, i32::MAX as u32]),
        (6, [MIN_SHIFT, MAX_SHIFT]),
        (7, [1, MAX_UNIT_X256]),
        (8, [0, MAX_WEIGHT]),
        (10, [0, MAX_WEIGHT]),
        (11, [1, MAX_TOLERANCE_MILLI]),
        (12, [0, MAX_RARE_PENALTY]),
        (13, [1, MAX_EM_START_PERCENT]),
        (14, [1, MAX_EM_STEP_PERCENT]),
    ];
    for (slot, values) in extremes {
        for value in values {
            let mut bytes = REAL.to_vec();
            set_field(&mut bytes, slot, value);
            assert!(
                run_on_a_sample_glyph(&bytes, &prepared),
                "field {slot} set to {value}"
            );
        }
    }
    let mut worst = REAL.to_vec();
    for (slot, value) in [
        (5, i32::MAX as u32),
        (6, MIN_SHIFT),
        (7, MAX_UNIT_X256),
        (8, MAX_WEIGHT),
        (9, MAX_WEIGHT),
        (10, MAX_WEIGHT),
        (11, 1),
        (12, MAX_RARE_PENALTY),
        (13, MAX_EM_START_PERCENT),
        (14, MAX_EM_STEP_PERCENT),
        (15, SHORTLIST as u32),
    ] {
        set_field(&mut worst, slot, value);
    }
    assert!(run_on_a_sample_glyph(&worst, &prepared));
}

#[test]
fn seeded_byte_flips_never_panic() {
    let prepared = prepare(&find_case("en-report", "clean"));
    let mut rng = corpus::SplitMix64::new(0x00C0_FFEE);
    let header = 8..crate::template_file::HEADER_LEN;
    let mut accepted = 0;
    let mut refused = 0;
    for _ in 0..300 {
        let mut bytes = REAL.to_vec();
        for _ in 0..1 + rng.below(3) {
            let at = match rng.below(4) {
                0 | 1 => header.start + rng.below(header.len() as u32) as usize,
                2 => crate::template_file::HEADER_LEN + rng.below(120_000) as usize,
                _ => rng.below(bytes.len() as u32) as usize,
            };
            bytes[at] ^= 1 << rng.below(8);
        }
        if run_on_a_sample_glyph(&bytes, &prepared) {
            accepted += 1;
        } else {
            refused += 1;
        }
    }
    assert!(
        refused > 0 && accepted > 0,
        "{accepted} accepted, {refused} refused"
    );
}

#[test]
fn every_page_reads_well_alone_on_clean_input() {
    for page in tuning_pages() {
        let scores = measure("clean", &[page]);
        for script in ["hangul", "hanzi"] {
            if scores.get(script).is_some_and(|tally| tally.total >= 100) {
                at_least(&scores, script, 93.0, true);
            }
        }
    }
}

#[test]
fn a_small_ideographic_mark_may_stand_anywhere_in_its_box_but_a_bar_may_not() {
    let recognizer = Recognizer::new().unwrap();
    let marks = |c: char| {
        recognizer.sizes[recognizer.templates().class_of(c).unwrap()] == Size::IdeographicMark
    };
    assert!(marks('。'));
    assert!(marks('，'));
    assert!(marks('、'));
    assert!(!marks('一'));
    assert!(!marks('.'));
    assert!(!marks(','));
    assert!(!marks('語'));
}

fn page_of(width: usize, height: usize, ink: &[(usize, usize, usize, usize)]) -> BitPage {
    let mut page = BitPage::with_rows(width, height);
    for y in 0..height {
        let mut row = vec![0u64; width.div_ceil(64)];
        for &(x0, y0, x1, y1) in ink {
            if y >= y0 && y < y1 {
                for x in x0..x1 {
                    row[x / 64] |= 1 << (x % 64);
                }
            }
        }
        page.push_row(&row);
    }
    page
}

#[test]
fn a_sliver_reaching_in_from_the_neighbour_is_cut_away_but_a_part_of_the_glyph_stays() {
    let region = InkBox {
        x0: 20,
        y0: 0,
        x1: 40,
        y1: 20,
    };
    let frame = Frame::new(0);
    let mut cutter = Cutter::new();
    let alone = page_of(60, 20, &[(25, 2, 38, 18)]);
    let (width, height, _) = cutter.cut(&alone, frame, region).unwrap();
    assert_eq!((width, height), (13, 16));

    let with_sliver = page_of(60, 20, &[(25, 2, 38, 18), (15, 5, 22, 7)]);
    let (width, height, _) = cutter.cut(&with_sliver, frame, region).unwrap();
    assert_eq!((width, height), (13, 16));
    assert_eq!(
        cutter
            .tight(width, height)
            .iter()
            .filter(|&&p| p != 0)
            .count(),
        13 * 16
    );

    let broken = page_of(60, 20, &[(20, 2, 30, 18), (30, 8, 38, 12)]);
    let (width, _, _) = cutter.cut(&broken, frame, region).unwrap();
    assert_eq!(width, 18);

    let big_stroke = page_of(60, 20, &[(10, 2, 30, 18)]);
    let (width, _, _) = cutter.cut(&big_stroke, frame, region).unwrap();
    assert_eq!(width, 10);
}

fn slanted_page(side: usize) -> BitPage {
    let mut page = BitPage::with_rows(side, side);
    for y in 0..side {
        let mut row = vec![0u64; side.div_ceil(64)];
        let from = 20 - y / 4;
        for x in from..from + 6 {
            row[x / 64] |= 1 << (x % 64);
        }
        page.push_row(&row);
    }
    page
}

#[test]
fn a_cut_along_a_tilt_fills_the_steps_of_a_stroke_and_takes_no_ink_away() {
    let page = slanted_page(64);
    let frame = Frame::new(14_000);
    let region = InkBox {
        x0: 8,
        y0: 8,
        x1: 38,
        y1: 52,
    };
    let mut cutter = Cutter::new();
    let (width, height, ink) = cutter.cut(&page, frame, region).unwrap();
    let cut = cutter.tight(width, height);
    let (mut nearest, mut kept) = (0, 0);
    for fy in region.y0..region.y1 {
        for fx in region.x0..region.x1 {
            let (x, y) = frame.page_pixel(i64::from(fx), i64::from(fy), page.width, page.height);
            let on_page = x >= 0 && y >= 0 && x < 64 && y < 64;
            if !on_page || !page.get(x as usize, y as usize) {
                continue;
            }
            nearest += 1;
            let (tx, ty) = ((fx - ink.x0) as usize, (fy - ink.y0) as usize);
            kept += usize::from(cut[ty * width + tx] != 0);
        }
    }
    assert_eq!(kept, nearest);
    assert!(cut.iter().filter(|&&pixel| pixel != 0).count() > nearest);
}

#[test]
fn a_small_glyph_on_a_tilted_page_is_cut_at_twice_the_resolution() {
    let page = slanted_page(48);
    let region = InkBox {
        x0: 8,
        y0: 8,
        x1: 38,
        y1: 30,
    };
    let mut cutter = Cutter::new();
    let (width, height, ink) = cutter.cut(&page, Frame::new(14_000), region).unwrap();
    let cut = cutter.tight(width, height);
    assert_eq!(height, 2 * (ink.y1 - ink.y0) as usize);
    for row in cut.chunks_exact(width) {
        let left = row.iter().position(|&pixel| pixel != 0).unwrap();
        let right = row.iter().rposition(|&pixel| pixel != 0).unwrap();
        assert!(left <= 1 && right + 2 >= width, "{row:?}");
        assert!(row[left..=right].iter().all(|&pixel| pixel != 0), "{row:?}");
    }
}

#[test]
fn a_cut_of_an_upright_page_is_the_page_itself() {
    let page = slanted_page(48);
    let region = InkBox {
        x0: 8,
        y0: 8,
        x1: 38,
        y1: 30,
    };
    let mut cutter = Cutter::new();
    let (width, height, _) = cutter.cut(&page, Frame::new(0), region).unwrap();
    let inked = cutter
        .tight(width, height)
        .iter()
        .filter(|&&pixel| pixel != 0)
        .count();
    assert_eq!(inked, 6 * 22);
}

fn ranked_of(classes: &[u32]) -> Ranked {
    let mut ranked = Ranked {
        items: [Candidate::default(); OUTPUT],
        len: classes.len(),
        farther_dash: 0,
    };
    for (at, &class) in classes.iter().enumerate() {
        ranked.items[at] = Candidate {
            class,
            distance: 100 * (at as u32 + 1),
        };
    }
    ranked
}

fn classes(ranked: &Ranked) -> Vec<u32> {
    ranked.items[..ranked.len]
        .iter()
        .map(|item| item.class)
        .collect()
}

#[test]
fn the_best_shape_that_the_size_penalty_ranks_low_is_kept_for_the_decoder() {
    let best = |class: u32| Candidate {
        class,
        distance: 9_000,
    };
    let mut ranked = ranked_of(&[0, 1, 2, 3, 4, 5, 6, 7]);
    keep_within(&mut ranked, best(6), 3);
    assert_eq!(classes(&ranked), vec![0, 1, 2, 6, 3, 4, 5, 7]);
    let mut ranked = ranked_of(&[0, 1, 2, 3, 4, 5, 6, 7]);
    keep_within(&mut ranked, best(9), 3);
    assert_eq!(classes(&ranked), vec![0, 1, 2, 9, 3, 4, 5, 6]);
    assert_eq!(ranked.items[3].distance, 9_000);
}

#[test]
fn the_best_shape_already_among_the_decoder_candidates_keeps_its_place() {
    let mut ranked = ranked_of(&[0, 1, 2, 3, 4]);
    let third = ranked.items[2];
    keep_within(&mut ranked, third, 3);
    assert_eq!(classes(&ranked), vec![0, 1, 2, 3, 4]);
}

#[test]
fn a_glyph_set_taller_than_its_templates_stays_a_candidate_of_the_decoder() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let others = "ゼぜぞ七てざずぎぐげ";
    let mut recognition = Recognition {
        shortlist: [Candidate::default(); SHORTLIST],
        len: 0,
        style: Style::Merged,
        ink: InkBox {
            x0: 1659,
            y0: 634,
            x1: 1702,
            y1: 674,
        },
    };
    for (at, c) in "で".chars().chain(others.chars()).enumerate() {
        recognition.shortlist[at] = Candidate {
            class: templates.class_of(c).unwrap() as u32,
            distance: 28_000 + 400 * at as u32,
        };
        recognition.len += 1;
    }
    let context = LineContext {
        em: 44 * EM_SCALE as i32,
        baseline: 676 * EM_SCALE as i32,
        middle: false,
        set_in_cells: false,
    };
    let ranked = recognizer.rank(&recognition, Some(&context));
    let read: Vec<char> = ranked.items[..CANDIDATES]
        .iter()
        .map(|item| templates.char_of(item.class as usize))
        .collect();
    assert!(read.contains(&'で'), "{read:?}");
    assert_ne!(read[0], 'で');
}

fn recognition_of(recognizer: &Recognizer, text: &str) -> Recognition {
    let templates = recognizer.templates();
    let mut recognition = Recognition {
        shortlist: [Candidate::default(); SHORTLIST],
        len: 0,
        style: Style::Merged,
        ink: InkBox {
            x0: 1659,
            y0: 634,
            x1: 1702,
            y1: 674,
        },
    };
    for (at, c) in text.chars().enumerate() {
        recognition.shortlist[at] = Candidate {
            class: templates.class_of(c).unwrap() as u32,
            distance: 28_000 + 400 * at as u32,
        };
        recognition.len += 1;
    }
    recognition
}

#[test]
fn the_confidence_distance_is_the_ranked_distance_under_the_committed_weights() {
    let recognizer = Recognizer::new().unwrap();
    let recognition = recognition_of(&recognizer, "でゼぜぞ七てざずぎぐげ");
    let context = LineContext {
        em: 44 * EM_SCALE as i32,
        baseline: 676 * EM_SCALE as i32,
        middle: false,
        set_in_cells: false,
    };
    let ranked = recognizer.rank(&recognition, Some(&context));
    for item in &ranked.items[..ranked.len] {
        assert_eq!(
            recognizer.confidence_distance(&recognition, item.class, Some(&context)),
            Some(item.distance)
        );
    }
}

#[test]
fn the_confidence_distance_does_not_move_with_the_template_weights() {
    let mut recognizer = Recognizer::new().unwrap();
    let recognition = recognition_of(&recognizer, "でゼぜぞ七てざずぎぐげ");
    let context = LineContext {
        em: 44 * EM_SCALE as i32,
        baseline: 676 * EM_SCALE as i32,
        middle: false,
        set_in_cells: false,
    };
    let class = recognition.shortlist[0].class;
    let judged = recognizer.confidence_distance(&recognition, class, Some(&context));
    recognizer.params.height_weight = 0;
    recognizer.params.offset_weight = 0;
    recognizer.params.width_weight = 0;
    recognizer.params.rare_penalty = 0;
    assert_eq!(
        recognizer.confidence_distance(&recognition, class, Some(&context)),
        judged
    );
    assert!(judged.unwrap() > recognition.shortlist[0].distance);
}

#[test]
fn a_class_outside_the_shortlist_has_no_confidence_distance() {
    let recognizer = Recognizer::new().unwrap();
    let recognition = recognition_of(&recognizer, "でゼ");
    let other = recognizer.templates().class_of('A').unwrap() as u32;
    assert_eq!(
        recognizer.confidence_distance(&recognition, other, None),
        None
    );
}

#[test]
fn the_committed_template_weights_are_those_confidence_is_judged_under() {
    let recognizer = Recognizer::new().unwrap();
    assert_eq!(Penalty::of(&recognizer.params), CONFIDENCE_PENALTY);
}

#[test]
fn look_alike_pairs_read_more_hangul_right_on_the_korean_tuning_pages() {
    let pages = ["ko-letter", "ko-small", "ko-mixed"];
    let hangul_right = |recognizer: &mut Recognizer| {
        let mut scores = Scores::new();
        for page in pages {
            score_page(&prepare(&find_case(page, "clean")), recognizer, &mut scores);
        }
        scores["hangul"].context
    };
    let without = hangul_right(&mut Recognizer::from_bytes(REAL).unwrap());
    let with = hangul_right(&mut Recognizer::new().unwrap());
    assert!(with > without, "{with} with pairs, {without} without");
}

#[test]
fn the_contexts_of_a_line_never_all_share_an_em() {
    let mut recognizer = Recognizer::from_bytes(REAL).unwrap();
    let mut lines = 0;
    let mut thirds = 0;
    for page in ["ja-schedule", "ko-tables", "en-memo"] {
        let prepared = prepare(&find_case(page, "clean"));
        let truth = &prepared.page.truth;
        let mut start = 0;
        while start < truth.chars.len() {
            let line = truth.chars[start].line;
            let end = truth.chars[start..]
                .iter()
                .position(|glyph| glyph.line != line)
                .map_or(truth.chars.len(), |n| start + n);
            let present: Vec<Recognition> = truth.chars[start..end]
                .iter()
                .filter_map(|glyph| {
                    recognizer.recognize(
                        &prepared.bits,
                        prepared.frame,
                        region_of(glyph, &prepared),
                    )
                })
                .collect();
            let contexts = recognizer.calibrations(&present, false);
            start = end;
            if contexts.len() < 2 {
                continue;
            }
            lines += 1;
            thirds += usize::from(contexts.len() == 3);
            assert_eq!(recognizer.calibrate(&present), Some(contexts[0]));
            assert!(contexts.len() <= 3, "{contexts:?}");
            assert!(
                contexts.iter().any(|context| context.em != contexts[0].em),
                "{contexts:?}"
            );
            if contexts.len() == 3 {
                assert_eq!(contexts[0].em, contexts[1].em);
                assert_ne!(contexts[0].baseline, contexts[1].baseline);
            }
        }
    }
    assert!(lines > 20, "{lines}");
    assert!(thirds > 0 && thirds < lines, "{thirds} of {lines}");
}

#[test]
fn the_distance_over_a_fixed_width_is_the_distance_over_the_slices() {
    let mut state = 0x9e37_79b9_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 16) as u16
    };
    for _ in 0..200 {
        let target: [i16; COARSE_LANES] = std::array::from_fn(|_| next() as i16);
        let stored: [u8; COARSE_LANES] = std::array::from_fn(|_| next() as u8);
        assert_eq!(
            squared_distance_of_lanes(&target, &stored),
            squared_distance(&target, &stored)
        );
    }
}

#[test]
fn every_centroid_has_the_place_of_its_style_among_those_of_its_class() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let mut placed = 0;
    for class in 0..templates.classes {
        let variants: Vec<usize> = templates.variants_of(class).collect();
        let merged = if variants.is_empty() {
            PLAIN_PLACE
        } else {
            MERGED_PLACE
        };
        assert_eq!(recognizer.places[class], merged, "class {class}");
        for (style, &row) in variants.iter().enumerate() {
            assert_eq!(recognizer.places[row], MERGED_PLACE + 1 + style as u8);
        }
        placed += 1 + variants.len();
    }
    assert_eq!(placed, templates.rows);
}

#[test]
fn the_embedded_recognizer_is_the_one_parsed_from_the_embedded_bytes() {
    let embedded = Recognizer::new().unwrap();
    let parsed = Recognizer::from_bytes(EMBEDDED)
        .unwrap()
        .with_pairs(EMBEDDED_PAIRS)
        .unwrap();
    assert_eq!(embedded.places, parsed.places);
    assert_eq!(embedded.rare, parsed.rare);
    assert_eq!(embedded.templates().chars(), parsed.templates().chars());
    assert_eq!(
        Recognizer::embedded_classes().unwrap(),
        parsed.templates().rows
    );
}

#[test]
fn a_glyph_pays_more_the_further_its_box_is_from_the_shape_of_its_class() {
    let recognizer = Recognizer::new().unwrap();
    let class = recognizer.templates().class_of('o').unwrap();
    let context = LineContext {
        em: 40 * EM_SCALE as i32,
        baseline: 100 * EM_SCALE as i32,
        middle: false,
        set_in_cells: false,
    };
    let paid: Vec<u32> = (1..=12)
        .map(|tenths| {
            let ink = InkBox {
                x0: 0,
                y0: 100 - 20 * tenths,
                x1: 20,
                y1: 100,
            };
            recognizer.penalty(class, Style::Merged, ink, &context)
        })
        .collect();
    let least = paid
        .iter()
        .position(|&cost| cost == *paid.iter().min().unwrap());
    let rising = &paid[least.unwrap()..];
    assert!(rising.len() >= 8, "{paid:?}");
    assert!(rising.windows(2).all(|pair| pair[0] < pair[1]), "{paid:?}");
}

#[test]
fn the_penalty_of_a_box_of_any_size_stays_at_its_bound() {
    let recognizer = Recognizer::new().unwrap();
    let class = recognizer.templates().class_of('o').unwrap();
    let context = LineContext {
        em: 1,
        baseline: 0,
        middle: false,
        set_in_cells: false,
    };
    let ink = InkBox {
        x0: i32::MIN / 2,
        y0: i32::MIN / 2,
        x1: i32::MAX / 2,
        y1: i32::MAX / 2,
    };
    assert_eq!(
        recognizer.penalty(class, Style::Merged, ink, &context),
        LARGEST_PENALTY
    );
}

#[test]
fn a_mark_in_the_middle_of_its_cell_fits_a_page_that_sets_its_marks_there() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let comma = templates.class_of('\u{3001}').unwrap();
    let middle = templates.middle(comma).unwrap();
    assert!(middle.offset > templates.shape(comma).offset);
    let (em, baseline) = (100, 1000);
    let center = baseline - i32::from(middle.offset) / 10;
    let half = i32::from(middle.height) / 20;
    let ink = InkBox {
        x0: 0,
        y0: center - half,
        x1: i32::from(middle.width) / 10,
        y1: center + half,
    };
    let context = |middle: bool| LineContext {
        em: em * EM_SCALE as i32,
        baseline: baseline * EM_SCALE as i32,
        middle,
        set_in_cells: false,
    };
    let penalty = |class: usize, middle: bool| {
        recognizer
            .matcher
            .penalty(class, Style::Merged, ink, &context(middle))
    };
    assert!(penalty(comma, true) * 20 < penalty(comma, false));
    let one = templates.class_of('\u{4E00}').unwrap();
    assert_eq!(templates.middle(one), None);
    assert_eq!(penalty(one, true), penalty(one, false));
}

#[test]
fn a_full_width_mark_is_a_small_glyph_of_an_ideographic_kind() {
    let small = ClassShape {
        height: 300,
        offset: 100,
        width: 300,
    };
    let tall = ClassShape {
        height: 900,
        ..small
    };
    assert!(is_full_width_mark('\u{3002}', small));
    assert!(!is_full_width_mark('\u{3002}', tall));
    assert!(!is_full_width_mark('.', small));
}

#[test]
fn a_jamo_is_a_rare_class_whose_confidence_leaves_the_prior_out() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let (first, after) = recognizer.matcher.apart()[0];
    let prior = |c: char| {
        let class = templates.class_of(c).unwrap();
        recognizer
            .matcher
            .prior_under(&Penalty::of(&recognizer.params), class)
    };
    let judged = |c: char| {
        let class = templates.class_of(c).unwrap() as u32;
        let mut shortlist = [Candidate::default(); SHORTLIST];
        shortlist[0] = Candidate {
            class,
            distance: 1000,
        };
        let recognition = Recognition {
            shortlist,
            len: 1,
            ink: InkBox::default(),
            style: Style::Merged,
        };
        recognizer
            .matcher
            .confidence_distance(&recognition, class, None)
            .unwrap()
    };
    for jamo in ['\u{3131}', '\u{3147}', '\u{3163}', '\u{3140}'] {
        let class = templates.class_of(jamo).unwrap() as u32;
        assert!((first..after).contains(&class), "{jamo}");
        assert_eq!(prior(jamo), recognizer.matcher.rare_prior(), "{jamo}");
        assert_eq!(judged(jamo), 1000, "{jamo}");
    }
    for other in ['\u{AC00}', 'o', '\u{3042}', '\u{4E00}'] {
        let class = templates.class_of(other).unwrap() as u32;
        assert!(!(first..after).contains(&class), "{other}");
        assert_eq!(prior(other), 0, "{other}");
    }
    assert!(judged('\u{FF21}') > 1000);
}

#[test]
fn a_mathematical_operator_is_a_rare_class_whose_confidence_leaves_the_prior_out() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let (first, after) = recognizer.matcher.apart()[1];
    for symbol in ['\u{221E}', '\u{2264}', '\u{2260}'] {
        let class = templates.class_of(symbol).unwrap();
        assert!((first..after).contains(&(class as u32)), "{symbol}");
        let prior = recognizer
            .matcher
            .prior_under(&Penalty::of(&recognizer.params), class);
        assert_eq!(prior, recognizer.matcher.rare_prior(), "{symbol}");
        let mut shortlist = [Candidate::default(); SHORTLIST];
        shortlist[0] = Candidate {
            class: class as u32,
            distance: 1000,
        };
        let recognition = Recognition {
            shortlist,
            len: 1,
            ink: InkBox::default(),
            style: Style::Merged,
        };
        let judged = recognizer
            .matcher
            .confidence_distance(&recognition, class as u32, None);
        assert_eq!(judged, Some(1000), "{symbol}");
    }
    for other in ['+', '=', 'x', '\u{3131}', '\u{2192}', '\u{2194}'] {
        let class = templates.class_of(other).unwrap();
        assert!(!(first..after).contains(&(class as u32)), "{other}");
    }
    let arrow = templates.class_of('\u{2192}').unwrap();
    let prior = recognizer
        .matcher
        .prior_under(&Penalty::of(&recognizer.params), arrow);
    assert_eq!(prior, 0);
}

#[test]
fn a_katakana_middle_dot_is_no_rare_class_on_a_line_of_cells() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let distances = |c: char, cells: bool| {
        let class = templates.class_of(c).unwrap() as u32;
        let mut shortlist = [Candidate::default(); SHORTLIST];
        shortlist[0] = Candidate {
            class,
            distance: 1000,
        };
        let recognition = Recognition {
            shortlist,
            len: 1,
            ink: InkBox::default(),
            style: Style::Merged,
        };
        let context = LineContext {
            em: 640,
            baseline: 640,
            middle: false,
            set_in_cells: cells,
        };
        let ranked = recognizer.matcher.rank(&recognition, Some(&context)).items[0].distance;
        let judged = recognizer
            .matcher
            .confidence_distance(&recognition, class, Some(&context))
            .unwrap();
        (ranked, judged)
    };
    let prior = recognizer.matcher.rare_prior();
    let (rare, doubted) = distances('\u{30FB}', false);
    let (home, trusted) = distances('\u{30FB}', true);
    assert_eq!(rare - home, prior);
    assert!(doubted > trusted);
    assert_eq!(distances('\u{FF21}', false), distances('\u{FF21}', true));
    assert_eq!(distances('\u{00B7}', false), distances('\u{00B7}', true));
}

#[test]
fn the_han_one_and_the_long_vowel_mark_rank_a_step_apart_on_a_line_of_cells() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let ranked_of = |chars: &[(char, u32)], cells: bool| {
        let mut shortlist = [Candidate::default(); SHORTLIST];
        for (slot, &(c, distance)) in shortlist.iter_mut().zip(chars) {
            *slot = Candidate {
                class: templates.class_of(c).unwrap() as u32,
                distance,
            };
        }
        let recognition = Recognition {
            shortlist,
            len: chars.len(),
            ink: InkBox::default(),
            style: Style::Merged,
        };
        let context = LineContext {
            em: 640,
            baseline: 640,
            middle: false,
            set_in_cells: cells,
        };
        let ranked = recognizer.matcher.rank(&recognition, Some(&context));
        let distance_of = |c: char| {
            ranked.items[..ranked.len]
                .iter()
                .find(|item| templates.char_of(item.class as usize) == c)
                .map(|item| item.distance)
                .unwrap()
        };
        chars
            .iter()
            .map(|&(c, _)| distance_of(c))
            .collect::<Vec<_>>()
    };
    let both = [
        ('\u{4E00}', 1000),
        ('\u{4E8C}', 1500),
        ('\u{30FC}', 900_000),
    ];
    let apart = ranked_of(&both, false);
    let tied = ranked_of(&both, true);
    assert!(apart[2] > apart[0] + 1);
    assert_eq!(tied, [apart[0], apart[1], apart[0] + 1]);
    let swapped = [('\u{30FC}', 1000), ('\u{4E00}', 900_000)];
    let apart = ranked_of(&swapped, false);
    assert_eq!(ranked_of(&swapped, true), [apart[0], apart[0] + 1]);
    let alone = [('\u{4E8C}', 1500), ('\u{30FC}', 2000)];
    assert_eq!(ranked_of(&alone, true), ranked_of(&alone, false));
}

#[test]
fn the_hyphen_and_the_en_dash_rank_a_step_apart_off_a_line_of_cells() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let ranked_of = |chars: &[(char, u32)], cells: bool| {
        let mut shortlist = [Candidate::default(); SHORTLIST];
        for (slot, &(c, distance)) in shortlist.iter_mut().zip(chars) {
            *slot = Candidate {
                class: templates.class_of(c).unwrap() as u32,
                distance,
            };
        }
        let recognition = Recognition {
            shortlist,
            len: chars.len(),
            ink: InkBox::default(),
            style: Style::Merged,
        };
        let context = LineContext {
            em: 640,
            baseline: 640,
            middle: false,
            set_in_cells: cells,
        };
        let ranked = recognizer.matcher.rank(&recognition, Some(&context));
        let distances = chars
            .iter()
            .map(|&(c, _)| {
                ranked.items[..ranked.len]
                    .iter()
                    .find(|item| templates.char_of(item.class as usize) == c)
                    .map(|item| item.distance)
                    .unwrap()
            })
            .collect::<Vec<_>>();
        (distances, ranked.farther_dash)
    };
    let both = [('\u{2013}', 1000), ('=', 1500), ('-', 900_000)];
    let (apart, none) = ranked_of(&both, true);
    let (tied, farther) = ranked_of(&both, false);
    assert!(apart[2] > apart[0] + 1);
    assert_eq!(tied, [apart[0], apart[1], apart[0] + 1]);
    assert_eq!((none, farther), (0, apart[2]));
    let alone = [('=', 1500), ('-', 2000)];
    assert_eq!(ranked_of(&alone, false), ranked_of(&alone, true));
    assert_eq!(ranked_of(&alone, false).1, 0);
}

#[test]
fn a_capital_i_ranks_a_step_behind_a_small_l_that_leads_off_a_line_of_cells() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let ranked_of = |chars: &[(char, u32)], cells: bool| {
        let mut shortlist = [Candidate::default(); SHORTLIST];
        for (slot, &(c, distance)) in shortlist.iter_mut().zip(chars) {
            *slot = Candidate {
                class: templates.class_of(c).unwrap() as u32,
                distance,
            };
        }
        let recognition = Recognition {
            shortlist,
            len: chars.len(),
            ink: InkBox::default(),
            style: Style::Merged,
        };
        let context = LineContext {
            em: 640,
            baseline: 640,
            middle: false,
            set_in_cells: cells,
        };
        let ranked = recognizer.matcher.rank(&recognition, Some(&context));
        let distance_of = |c: char| {
            ranked.items[..ranked.len]
                .iter()
                .find(|item| templates.char_of(item.class as usize) == c)
                .map(|item| item.distance)
                .unwrap()
        };
        chars
            .iter()
            .map(|&(c, _)| distance_of(c))
            .collect::<Vec<_>>()
    };
    let both = [('l', 1000), ('t', 1500), ('I', 900_000)];
    let apart = ranked_of(&both, true);
    let tied = ranked_of(&both, false);
    assert!(apart[2] > apart[0] + 1);
    assert_eq!(tied, [apart[0], apart[1], apart[0] + 1]);
    let alone = [('t', 1500), ('I', 2000)];
    assert_eq!(ranked_of(&alone, false), ranked_of(&alone, true));
    let capital = [('I', 1000), ('t', 1500), ('l', 900_000)];
    assert_eq!(ranked_of(&capital, false), ranked_of(&capital, true));
    let behind = [('t', 0), ('l', 100_000), ('I', 900_000)];
    assert_eq!(ranked_of(&behind, false), ranked_of(&behind, true));
}

#[test]
fn an_asterisk_set_in_the_middle_of_its_line_fits_as_well_as_a_raised_one() {
    let recognizer = Recognizer::new().unwrap();
    let templates = recognizer.templates();
    let context = LineContext {
        em: 100 * EM_SCALE as i32,
        baseline: 1000 * EM_SCALE as i32,
        middle: false,
        set_in_cells: false,
    };
    let penalty = |c: char, offset: i32| {
        let class = templates.class_of(c).unwrap();
        let shape = templates.shape(class);
        let (center, half) = (1000 - offset / 10, i32::from(shape.height) / 20);
        let ink = InkBox {
            x0: 0,
            y0: center - half,
            x1: i32::from(shape.width) / 10,
            y1: center + half,
        };
        recognizer.penalty(class, Style::Merged, ink, &context)
    };
    let offset = |c: char| i32::from(templates.shape(templates.class_of(c).unwrap()).offset);
    let raised = penalty('*', offset('*'));
    let middle = penalty('*', i32::from(MIDDLE_OFFSET_MILLI));
    assert!(middle <= raised + recognizer.rare_prior() / 20);
    assert!(penalty('*', 100) > 20 * middle.max(1));
    assert!(penalty('"', offset('"') - 200) > 20 * middle.max(1));
}
