use std::sync::Mutex;
use std::sync::OnceLock;

use corpus::Degradation;
use corpus::EvalCase;
use corpus::GrayImage;
use corpus::Page;
use corpus::Rect;
use corpus::SplitMix64;
use corpus::line_recall;
use corpus::pages_dir;
use corpus::skew_error;

use super::*;
use crate::ALLOCATOR;
use crate::testkit::dithered;
use crate::work;

const SKEW_TOLERANCE: f32 = 0.2;
const PIPELINE_HEAP_BUDGET: isize = 4 << 20;
const HEAP_BOUND: isize = 20 << 20;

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

fn rows_of(image: &GrayImage) -> impl Iterator<Item = &[u8]> {
    image.pixels.chunks_exact(image.width)
}

fn spec_of(image: &GrayImage, dpi: u32) -> PageSpec {
    PageSpec {
        width: image.width,
        height: image.height,
        dpi,
    }
}

fn built(case: &EvalCase) -> Page {
    let clean = case.load_clean(&pages_dir()).unwrap();
    case.build(&clean)
}

fn corpus_rect(line: &Line) -> Rect {
    let b = line.bounds;
    Rect::new(b.x0, b.y0, b.x1, b.y1)
}

#[derive(Clone, Debug)]
struct Measured {
    page: &'static str,
    profile: &'static str,
    held_out: bool,
    skew_error: f32,
    recall: f64,
    ink_in_every_truth_box: bool,
    global_match: Option<f64>,
    reading_order_kept: bool,
}

fn global_match(page: &Page, bits: &BitPage) -> f64 {
    let image = &page.image;
    let mut same = 0usize;
    for y in 0..image.height {
        for x in 0..image.width {
            same += usize::from((image.get(x, y) < 128) == bits.get(x, y));
        }
    }
    same as f64 / (image.width * image.height) as f64
}

fn every_truth_box_has_ink(page: &Page, bits: &BitPage, scale: Scale) -> bool {
    let (fx, fy) = (
        scale.width as f32 / scale.input_width as f32,
        scale.height as f32 / scale.input_height as f32,
    );
    page.truth.lines.iter().all(|line| {
        let r = line.rect;
        let x0 = (r.x0 * fx).floor().max(0.0) as usize;
        let y0 = (r.y0 * fy).floor().max(0.0) as usize;
        let x1 = ((r.x1 * fx).ceil() as usize).min(bits.width);
        let y1 = ((r.y1 * fy).ceil() as usize).min(bits.height);
        (y0..y1).any(|y| (x0..x1).any(|x| bits.get(x, y)))
    })
}

fn predicted_order_follows_truth(page: &Page, lines: &[Line]) -> bool {
    let mut previous = None;
    for truth in &page.truth.lines {
        let best = lines
            .iter()
            .enumerate()
            .map(|(index, line)| (index, truth.rect.iou(&corpus_rect(line))))
            .filter(|&(_, iou)| iou >= 0.5)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((index, _)) = best {
            if previous.is_some_and(|p| index < p) {
                return false;
            }
            previous = Some(index);
        }
    }
    true
}

fn measure(case: &EvalCase) -> Measured {
    let page = built(case);
    let (bits, scale) = binarize(spec_of(&page.image, dpi_of(case)), rows_of(&page.image)).unwrap();
    let layout = analyze_bits(&bits, scale);
    let predicted: Vec<Rect> = layout.lines.iter().map(corpus_rect).collect();
    let direct = scale.width == page.image.width && scale.height == page.image.height;
    Measured {
        page: case.page,
        profile: case.profile.name,
        held_out: case.is_held_out(),
        skew_error: skew_error(case.skew_degrees(), layout.skew.degrees()),
        recall: line_recall(&page.truth.rects(), &predicted),
        ink_in_every_truth_box: every_truth_box_has_ink(&page, &bits, scale),
        global_match: (direct && case.profile.name == "clean").then(|| global_match(&page, &bits)),
        reading_order_kept: case.profile.name != "clean"
            || predicted_order_follows_truth(&page, &layout.lines),
    }
}

fn measure_all(cases: Vec<EvalCase>) -> Vec<Measured> {
    let queue = Mutex::new(cases);
    let results = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let measured = measure(&case);
                    results.lock().unwrap().push(measured);
                }
            });
        }
    });
    let mut all = results.into_inner().unwrap();
    all.sort_by_key(|m| (m.profile, m.page));
    all
}

fn upright_cases() -> Vec<EvalCase> {
    corpus::cases()
        .into_iter()
        .filter(|case| case.profile.name != "rot90")
        .collect()
}

fn measured() -> &'static Vec<Measured> {
    static ALL: OnceLock<Vec<Measured>> = OnceLock::new();
    ALL.get_or_init(|| measure_all(upright_cases()))
}

fn by_profile(profile: &str, held_out: bool) -> Vec<&'static Measured> {
    measured()
        .iter()
        .filter(|m| m.profile == profile && m.held_out == held_out)
        .collect()
}

fn group(held_out: bool) -> &'static str {
    if held_out { "held-out" } else { "tuning" }
}

fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

#[test]
fn skew_is_within_a_fifth_of_a_degree_on_every_page_and_profile() {
    for held_out in [true, false] {
        for profile in [
            "clean",
            "scan",
            "rot2",
            "rot5",
            "rot15",
            "scan150",
            "scan100",
            "scan-dark",
            "photo",
        ] {
            let found = by_profile(profile, held_out);
            let errors: Vec<f32> = found.iter().map(|m| m.skew_error).collect();
            let worst = errors.iter().copied().fold(0.0, f32::max);
            println!(
                "skew {:8} {profile:10} median {:.3} worst {worst:.3}",
                group(held_out),
                median(errors.clone())
            );
            for m in found {
                assert!(
                    m.skew_error <= SKEW_TOLERANCE,
                    "{}/{} skew error {}",
                    m.page,
                    m.profile,
                    m.skew_error
                );
            }
        }
    }
}

#[test]
fn skew_follows_the_corpus_rotation_sign() {
    let case = corpus::cases()
        .into_iter()
        .find(|case| case.name() == "ko-minutes/rot5")
        .unwrap();
    assert_eq!(case.skew_degrees(), 5.0);
    let page = built(&case);
    let layout = analyze(spec_of(&page.image, 300), rows_of(&page.image)).unwrap();
    assert!((layout.skew.degrees() - 5.0).abs() <= SKEW_TOLERANCE);
}

#[test]
fn line_recall_meets_the_thresholds() {
    let strict = ["clean", "scan", "rot2", "rot5", "scan150", "scan-dark"];
    let relaxed = ["rot15", "scan100", "photo"];
    for held_out in [true, false] {
        for (profiles, threshold) in [(&strict[..], 0.97), (&relaxed[..], 0.9)] {
            for &profile in profiles {
                let found = by_profile(profile, held_out);
                let recalls: Vec<f64> = found.iter().map(|m| m.recall).collect();
                let mean = recalls.iter().sum::<f64>() / recalls.len() as f64;
                let worst = recalls.iter().copied().fold(1.0, f64::min);
                println!(
                    "recall {:8} {profile:10} mean {mean:.3} worst {worst:.3}",
                    group(held_out)
                );
                for m in found {
                    assert!(
                        m.recall >= threshold,
                        "{}/{} recall {}",
                        m.page,
                        m.profile,
                        m.recall
                    );
                }
            }
        }
    }
}

#[test]
fn lines_of_clean_pages_come_in_reading_order() {
    for m in by_profile("clean", true)
        .into_iter()
        .chain(by_profile("clean", false))
    {
        assert!(m.reading_order_kept, "{}", m.page);
    }
}

#[test]
fn clean_pages_match_a_global_threshold() {
    for m in by_profile("clean", true)
        .into_iter()
        .chain(by_profile("clean", false))
    {
        let matched = m.global_match.unwrap();
        println!("match {:16} {matched:.4}", m.page);
        assert!(matched >= 0.995, "{} matches {matched}", m.page);
    }
}

#[test]
fn degraded_pages_keep_the_ink_of_every_truth_line() {
    for m in measured() {
        assert!(m.ink_in_every_truth_box, "{}/{}", m.page, m.profile);
    }
}

#[test]
fn quarter_turned_pages_are_a_known_gap() {
    let cases: Vec<EvalCase> = corpus::cases()
        .into_iter()
        .filter(|case| case.profile.name == "rot90")
        .collect();
    let results = measure_all(cases);
    for m in &results {
        println!(
            "rot90 {:16} recall {:.3} skew error {:.1}",
            m.page, m.recall, m.skew_error
        );
    }
    assert_eq!(results.len(), corpus::PAGES.len());
}

fn tiled(clean: &GrayImage, columns: usize, rows: usize, quarter: bool) -> GrayImage {
    let (tile_width, tile_height) = if quarter {
        (clean.width / 2, clean.height / 2)
    } else {
        (clean.width, clean.height)
    };
    let mut image = GrayImage::filled(tile_width * columns, tile_height * rows, 255);
    for y in 0..image.height {
        for x in 0..image.width {
            image.set(x, y, clean.get(x % tile_width, y % tile_height));
        }
    }
    image
}

fn work_of(image: &GrayImage) -> u64 {
    work::take();
    analyze(spec_of(image, 300), rows_of(image)).unwrap();
    work::take()
}

#[test]
fn work_grows_linearly_with_the_page() {
    for name in ["ko-two-columns", "en-report", "ko-tables"] {
        let case = EvalCase {
            page: name,
            profile: &corpus::PROFILES[0],
        };
        let clean = case.load_clean(&pages_dir()).unwrap().image;
        let once = tiled(&clean, 1, 1, true);
        let four_times = tiled(&clean, 2, 2, true);
        let (small, large) = (work_of(&once), work_of(&four_times));
        println!(
            "work {name:16} N {small} 4N {large} ratio {:.2}",
            large as f64 / small as f64
        );
        assert!(
            large <= 5 * small + 10_000,
            "{name}: {large} against {small}"
        );
        assert!(large >= 3 * small, "{name}: the counter missed the growth");
    }
}

#[test]
fn work_grows_linearly_on_a_page_with_a_table_grid() {
    let case = corpus::cases()
        .into_iter()
        .find(|case| case.name() == "ko-tables/scan")
        .unwrap();
    let page = built(&case);
    let (small, large) = {
        let top_left = GrayImage {
            width: page.image.width / 2,
            height: page.image.height / 2,
            pixels: (0..page.image.height / 2)
                .flat_map(|y| {
                    page.image.pixels
                        [y * page.image.width..y * page.image.width + page.image.width / 2]
                        .to_vec()
                })
                .collect(),
        };
        let four = tiled(&top_left, 2, 2, false);
        (work_of(&top_left), work_of(&four))
    };
    println!("work grid N {small} 4N {large}");
    assert!(large <= 5 * small + 10_000);
}

fn heap_of_pipeline(image: &GrayImage, dpi: u32) -> (isize, Result<Layout, StageError>) {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let result = analyze(spec_of(image, dpi), rows_of(image));
    let peak = ALLOCATOR.thread_peak() - baseline;
    (peak, result)
}

#[test]
fn the_pipeline_stays_within_its_heap_budget_on_an_a4_scan() {
    for name in [
        "ko-tables/scan",
        "zh-hans-notice/scan",
        "ko-small/scan",
        "ko-two-columns/photo",
    ] {
        let case = corpus::cases()
            .into_iter()
            .find(|case| case.name() == name)
            .unwrap();
        let page = built(&case);
        let (peak, result) = heap_of_pipeline(&page.image, 300);
        let layout = result.unwrap();
        println!(
            "heap {name:24} peak {peak} bytes, {} lines",
            layout.lines.len()
        );
        assert!(peak <= PIPELINE_HEAP_BUDGET, "{name}: {peak}");
    }
}

fn assert_survives(image: &GrayImage, dpi: u32) -> Result<Layout, StageError> {
    let (peak, result) = heap_of_pipeline(image, dpi);
    assert!(peak <= HEAP_BOUND, "peak {peak}");
    result
}

#[test]
fn an_all_black_page_has_no_lines() {
    let layout = assert_survives(&GrayImage::filled(2480, 3508, 0), 300).unwrap();
    assert!(layout.lines.is_empty());
}

#[test]
fn an_all_white_page_has_no_lines() {
    let layout = assert_survives(&GrayImage::filled(2480, 3508, 255), 300).unwrap();
    assert!(layout.lines.is_empty());
    assert_eq!(layout.skew, Skew::default());
}

#[test]
fn a_noise_page_is_read_as_whatever_it_is() {
    let mut rng = SplitMix64::new(7);
    let mut image = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut image.pixels {
        *pixel = rng.below(256) as u8;
    }
    assert_survives(&image, 300).unwrap();
}

#[test]
fn a_dithered_photo_on_a_text_page_costs_no_text_line() {
    let case = corpus::cases()
        .into_iter()
        .find(|case| case.name() == "en-dense/clean")
        .unwrap();
    let page = built(&case);
    assert!(page.truth.lines.iter().all(|line| line.rect.y1 < 2300.0));
    for (name, level, seed) in [
        ("ordered", 4, 0),
        ("ordered dark", 10, 0),
        ("random", 8, 5),
        ("random light", 3, 9),
    ] {
        let image = dithered(&page.image, 740, 2300, 1000, level, seed);
        let (peak, result) = heap_of_pipeline(&image, 300);
        let layout = result.unwrap();
        let predicted: Vec<Rect> = layout.lines.iter().map(corpus_rect).collect();
        let recall = line_recall(&page.truth.rects(), &predicted);
        println!("dither {name:13} recall {recall:.3} peak {peak} bytes");
        assert!(recall >= 0.97, "{name}: recall {recall}");
        assert!(peak <= PIPELINE_HEAP_BUDGET, "{name}: peak {peak}");
    }
}

fn paper_on_a_white_desk(width: usize, height: usize, margin: usize, seed: u64) -> GrayImage {
    let mut rng = SplitMix64::new(seed);
    let mut image = GrayImage::filled(width, height, 255);
    for y in margin..height {
        for x in margin..width {
            let noise = (rng.below(25) + rng.below(25)) as i32 - 24;
            image.set(x, y, (205 + noise / 2) as u8);
        }
    }
    for row in 0..12 {
        for glyph in 0..30 {
            let (left, top) = (300 + glyph * 46, 400 + row * 70);
            for y in top..top + 44 {
                for x in left..left + 40 {
                    let ring = x < left + 6 || x >= left + 34 || y < top + 6 || y >= top + 38;
                    let bar = (left + 17..left + 23).contains(&x);
                    if ring || bar {
                        image.set(x, y, 40);
                    }
                }
            }
        }
    }
    image
}

#[test]
fn the_ragged_edge_of_a_photographed_page_adds_no_line() {
    let image = paper_on_a_white_desk(2480, 1800, 60, 11);
    let layout = analyze(spec_of(&image, 300), rows_of(&image)).unwrap();
    let outside: Vec<&Line> = layout
        .lines
        .iter()
        .filter(|line| line.bounds.x0 < 250.0 || line.bounds.y0 < 380.0)
        .collect();
    assert!(outside.is_empty(), "{} lines on the edge", outside.len());
    assert_eq!(layout.lines.len(), 12);
}

#[test]
fn a_page_one_pixel_wide_is_handled() {
    let image = GrayImage::filled(1, 500, 0);
    assert!(assert_survives(&image, 300).unwrap().lines.is_empty());
    let image = GrayImage::filled(1, 1, 0);
    assert!(assert_survives(&image, 300).unwrap().lines.is_empty());
    let image = GrayImage::filled(500, 1, 0);
    assert!(assert_survives(&image, 72).unwrap().lines.is_empty());
}

#[test]
fn a_page_with_no_rows_is_refused() {
    let image = GrayImage::filled(100, 0, 255);
    assert_eq!(
        assert_survives(&image, 300).unwrap_err(),
        StageError::InvalidPage
    );
    let empty: [&[u8]; 0] = [];
    let spec = PageSpec {
        width: 100,
        height: 10,
        dpi: 300,
    };
    assert_eq!(analyze(spec, empty).unwrap_err(), StageError::BadRows);
}

#[test]
fn a_huge_declared_size_is_refused_before_any_row_is_read() {
    let spec = PageSpec {
        width: 4_000_000,
        height: 4_000_000,
        dpi: 300,
    };
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let never: [&[u8]; 0] = [];
    assert_eq!(analyze(spec, never).unwrap_err(), StageError::TooLarge);
    assert!(ALLOCATOR.thread_peak() - baseline < 1 << 20);
    let spec = PageSpec {
        width: 30_000,
        height: 30_000,
        dpi: 300,
    };
    let never: [&[u8]; 0] = [];
    assert_eq!(analyze(spec, never).unwrap_err(), StageError::TooLarge);
}

#[test]
fn pages_at_other_resolutions_read_like_300_and_their_boxes_map_back() {
    let case = corpus::cases()
        .into_iter()
        .find(|case| case.name() == "ko-minutes/clean")
        .unwrap();
    let clean = case.load_clean(&pages_dir()).unwrap();
    for dpi in [450, 199, 150, 100, 72] {
        let page = Degradation::Downscale { dpi }.apply(&clean, 0);
        let layout = analyze(spec_of(&page.image, dpi), rows_of(&page.image)).unwrap();
        assert_eq!(layout.scale.dpi, 300, "{dpi}");
        let predicted: Vec<Rect> = layout.lines.iter().map(corpus_rect).collect();
        let recall = line_recall(&page.truth.rects(), &predicted);
        println!(
            "dpi {dpi:4} working dpi {} recall {recall:.3}",
            layout.scale.dpi
        );
        for line in &layout.lines {
            assert!(
                line.bounds.x1 <= page.image.width as f32 + 1.0
                    && line.bounds.y1 <= page.image.height as f32 + 1.0
            );
        }
        assert!(recall >= 0.9, "{dpi}: recall {recall}");
    }
}

#[test]
fn pages_under_the_quality_profiles_are_identical_bit_for_bit_on_a_second_run() {
    let case = corpus::cases()
        .into_iter()
        .find(|case| case.name() == "zh-hant-terms/scan")
        .unwrap();
    let page = built(&case);
    let first = binarize(spec_of(&page.image, 300), rows_of(&page.image))
        .unwrap()
        .0;
    let second = binarize(spec_of(&page.image, 300), rows_of(&page.image))
        .unwrap()
        .0;
    assert!((0..first.height).all(|y| first.row(y) == second.row(y)));
}
