use std::sync::Mutex;
use std::sync::OnceLock;

use corpus::Degradation;
use corpus::EvalCase;
use corpus::GrayImage;
use corpus::SplitMix64;
use corpus::cases;
use corpus::char_error_rate;
use corpus::pages_dir;

use super::*;
use crate::ALLOCATOR;
use crate::error::ErrorKind;
use crate::input::PageSpec;
use crate::options::Limits;
use crate::reader::Engine;
use crate::reader::ReadOptions;
use crate::testkit::dense_stripe_page;
use crate::testkit::dots;
use crate::testkit::dotted_rows;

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

fn image_of(case: &EvalCase) -> (GrayImage, String) {
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    (page.image, page.truth.text())
}

fn read_image(image: &GrayImage, dpi: u32, options: &Options) -> Result<Text> {
    read_gray(image.width, image.height, Some(dpi), &image.pixels, options)
}

#[test]
#[ignore = "prints what the public API gives for one page, run by hand"]
fn one_page_by_hand() {
    let page = std::env::var("PAGE").unwrap_or("ko-tables".into());
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let case = find_case(&page, &profile);
    let (image, truth) = image_of(&case);
    let started = std::time::Instant::now();
    let minc: f32 = std::env::var("MINC")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.2);
    let text = read_image(
        &image,
        dpi_of(&case),
        &Options::default().min_confidence(minc),
    )
    .unwrap();
    println!(
        "{page}/{profile} cer {:.4} rotation {} skew {:.2} lines {} rules {} in {:?}",
        char_error_rate(&truth, &text.to_plain_string()),
        text.rotation,
        text.skew,
        text.lines.len(),
        text.rules.len(),
        started.elapsed()
    );
    for line in text.lines.iter().take(
        std::env::var("LINES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6),
    ) {
        println!("{:?}", line.bounds);
        for word in &line.words {
            println!("   {:5.3} {:?} {}", word.confidence, word.bounds, word.text);
        }
    }
    for rule in text.rules.iter().take(12) {
        println!("{rule:?}");
    }
}

fn mean_cer_at(pages: &[&str], profile: &str, options: &Options) -> f64 {
    let list: Vec<EvalCase> = pages.iter().map(|page| find_case(page, profile)).collect();
    let queue = Mutex::new(list);
    let sum = Mutex::new(0.0);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let (image, truth) = image_of(&case);
                    let text = read_image(&image, dpi_of(&case), options).unwrap();
                    *sum.lock().unwrap() += char_error_rate(&truth, &text.to_plain_string());
                }
            });
        }
    });
    sum.into_inner().unwrap() / pages.len() as f64
}

fn tuning_pages() -> Vec<&'static str> {
    corpus::PAGES
        .iter()
        .copied()
        .filter(|page| !corpus::HELD_OUT.contains(page))
        .collect()
}

#[test]
#[ignore = "prints the error rate of the tuning pages for each confidence threshold, run by hand"]
fn error_rate_by_confidence_threshold() {
    let pages = tuning_pages();
    for profile in ["clean", "scan"] {
        for threshold in [0.0, 0.1, 0.2, 0.25, 0.3, 0.35, 0.4, 0.5] {
            let options = Options::default().min_confidence(threshold);
            println!(
                "{profile} threshold {threshold:.2} cer {:.4}",
                mean_cer_at(&pages, profile, &options)
            );
        }
    }
}

#[test]
#[ignore = "prints the error rate of the tuning pages with the language model, run by hand"]
fn tuning_error_rates() {
    let pages = tuning_pages();
    for profile in ["clean", "scan", "rot90"] {
        println!(
            "tuning {profile} cer {:.4}",
            mean_cer_at(&pages, profile, &Options::default())
        );
    }
}

fn turned_reads(page: &str, profile: &str) -> (String, [String; 3]) {
    let case = find_case(page, profile);
    let clean = case.load_clean(&pages_dir()).unwrap();
    let upright = case.build(&clean);
    let read = |image: &GrayImage| {
        read_image(image, dpi_of(&case), &Options::default())
            .unwrap()
            .to_plain_string()
    };
    let turns = [90.0, 180.0, 270.0]
        .map(|degrees| read(&Degradation::Rotate { degrees }.apply(&upright, 1).image));
    (read(&upright.image), turns)
}

#[test]
fn a_turned_tuning_page_reads_exactly_like_the_upright_one() {
    for profile in ["clean", "scan"] {
        let list = Mutex::new(tuning_pages());
        let failures = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    loop {
                        let next = list.lock().unwrap().pop();
                        let Some(page) = next else {
                            break;
                        };
                        let truth = {
                            let case = find_case(page, profile);
                            image_of(&case).1
                        };
                        let (upright, turns) = turned_reads(page, profile);
                        let words = corpus::word_accuracy(&truth, &upright);
                        for (degrees, text) in [90, 180, 270].into_iter().zip(&turns) {
                            let turned = corpus::word_accuracy(&truth, text);
                            if turned != words || *text != upright {
                                failures.lock().unwrap().push(format!(
                                    "{page}/{profile} turned {degrees}: words {turned} against {words}"
                                ));
                            }
                        }
                    }
                });
            }
        });
        let failures = failures.into_inner().unwrap();
        assert!(failures.is_empty(), "{failures:#?}");
    }
}

const HEAP_BOUND: isize = 20 << 20;
const GATE_PROFILES: [&str; 5] = ["clean", "scan", "rot5", "scan150", "rot90"];
const GATE_CHAR_CEILING: [(&str, f64, f64); 5] = [
    ("clean", 0.060, 0.040),
    ("scan", 0.052, 0.036),
    ("rot5", 0.057, 0.040),
    ("scan150", 0.064, 0.041),
    ("rot90", 0.060, 0.040),
];

#[test]
#[ignore = "prints the error rate of every page under the profiles in PROFILES, run by hand"]
fn every_page_by_profile() {
    let wanted = std::env::var("PROFILES").unwrap_or("clean,scan,photo".into());
    let list: Vec<EvalCase> = cases()
        .into_iter()
        .filter(|case| wanted.split(',').any(|name| name == case.profile.name))
        .collect();
    for read in measure_reads(list, &[true]) {
        println!(
            "CER {} {} {:.4} lines {} written {} wanted {} junk {}",
            read.name,
            if corpus::HELD_OUT.contains(&read.name.split('/').next().unwrap()) {
                "held"
            } else {
                "tune"
            },
            read.cer,
            read.lines,
            read.written,
            read.wanted,
            read.junk
        );
    }
}

#[test]
#[ignore = "prints a stage by stage trace of one page and writes its pictures to /tmp, run by hand"]
fn trace_by_hand() {
    let page = std::env::var("PAGE").unwrap_or("en-memo".into());
    let profile = std::env::var("PROFILE").unwrap_or("photo".into());
    let case = find_case(&page, &profile);
    let clean = case.load_clean(&pages_dir()).unwrap();
    let built = case.build(&clean);
    let image = &built.image;
    corpus::write_png(
        std::path::Path::new(&format!("/tmp/trace-{page}-{profile}-gray.png")),
        image,
    )
    .unwrap();
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let rows = image.pixels.chunks_exact(image.width);
    let (bits, scale) = crate::pipeline::binarize(spec, rows).unwrap();
    let mut flat = GrayImage {
        width: bits.width,
        height: bits.height,
        pixels: vec![255; bits.width * bits.height],
    };
    let mut ink = 0usize;
    for y in 0..bits.height {
        for x in 0..bits.width {
            if bits.get(x, y) {
                flat.pixels[y * bits.width + x] = 0;
                ink += 1;
            }
        }
    }
    corpus::write_png(
        std::path::Path::new(&format!("/tmp/trace-{page}-{profile}-bits.png")),
        &flat,
    )
    .unwrap();
    println!(
        "ink {ink} of {} ({:.2} percent)",
        flat.pixels.len(),
        100.0 * ink as f64 / flat.pixels.len() as f64
    );
    let all = crate::components::extract(&bits, crate::rules::speck_pixels(scale), 1 << 20);
    let split = crate::rules::split(&all, scale);
    println!(
        "components {} text {} line_art {} drawing {}",
        all.len(),
        split.text.len(),
        split.line_art.len(),
        split.drawing.len()
    );
    let mut engine = Engine::new().unwrap();
    let (quarter, layout) = engine.choose_orientation(&bits, &split, scale);
    println!(
        "quarter {quarter} skew {:.2} lines {} truth lines {}",
        layout.skew.degrees(),
        layout.lines.len(),
        built.truth.lines.len()
    );
    let truth = built.truth.rects();
    let mut junk = 0;
    for line in &layout.lines {
        let b = line.bounds;
        let (cx, cy) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
        let hit = truth
            .iter()
            .any(|r| cx >= r.x0 && cx <= r.x1 && cy >= r.y0 && cy <= r.y1);
        junk += usize::from(!hit);
    }
    let mut boxes = flat.clone();
    for line in &layout.lines {
        let b = line.bounds;
        let (x0, x1) = (b.x0.max(0.0) as usize, (b.x1 as usize).min(boxes.width - 1));
        let (y0, y1) = (
            b.y0.max(0.0) as usize,
            (b.y1 as usize).min(boxes.height - 1),
        );
        for x in x0..=x1 {
            for y in [y0, y1] {
                boxes.pixels[y * boxes.width + x] = 100;
            }
        }
        for y in y0..=y1 {
            for x in [x0, x1] {
                boxes.pixels[y * boxes.width + x] = 100;
            }
        }
    }
    corpus::write_png(
        std::path::Path::new(&format!("/tmp/trace-{page}-{profile}-boxes.png")),
        &boxes,
    )
    .unwrap();
    println!("junk lines (center outside every truth box) {junk}");
    let text = read_image(image, 300, &Options::default()).unwrap();
    let out = text.to_plain_string();
    println!(
        "cer {:.4} output chars {} truth chars {}",
        char_error_rate(&built.truth.text(), &out),
        out.chars().filter(|c| !c.is_whitespace()).count(),
        built
            .truth
            .text()
            .chars()
            .filter(|c| !c.is_whitespace())
            .count()
    );
    println!("{}", out.chars().take(600).collect::<String>());
}

struct Measured {
    name: String,
    profile: &'static str,
    with_model: bool,
    cer: f64,
    heap: isize,
    lines: usize,
    written: usize,
    wanted: usize,
    junk: usize,
}

fn measure_reads(list: Vec<EvalCase>, models: &[bool]) -> Vec<Measured> {
    let queue = Mutex::new(list);
    let found = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let (image, truth) = image_of(&case);
                    let rects = case
                        .build(&case.load_clean(&pages_dir()).unwrap())
                        .truth
                        .rects();
                    for &with_model in models {
                        let options = Options::default().language_model(with_model);
                        let (outcome, heap) = heap_within(&image, dpi_of(&case), &options);
                        let text = outcome.unwrap();
                        found.lock().unwrap().push(Measured {
                            name: case.name(),
                            profile: case.profile.name,
                            with_model,
                            cer: char_error_rate(&truth, &text.to_plain_string()),
                            heap,
                            lines: text.lines.len(),
                            written: text
                                .to_plain_string()
                                .chars()
                                .filter(|c| !c.is_whitespace())
                                .count(),
                            junk: text
                                .lines
                                .iter()
                                .filter(|line| {
                                    let b = line.bounds;
                                    let (cx, cy) = ((b.x0 + b.x1) / 2.0, (b.y0 + b.y1) / 2.0);
                                    !rects.iter().any(|r| {
                                        cx >= r.x0 && cx <= r.x1 && cy >= r.y0 && cy <= r.y1
                                    })
                                })
                                .map(|line| {
                                    line.text.chars().filter(|c| !c.is_whitespace()).count()
                                })
                                .sum(),
                            wanted: truth.chars().filter(|c| !c.is_whitespace()).count(),
                        });
                    }
                }
            });
        }
    });
    let mut all = found.into_inner().unwrap();
    all.sort_by(|a, b| (&a.name, a.with_model).cmp(&(&b.name, b.with_model)));
    all
}

fn gate_reads() -> &'static Vec<Measured> {
    static READS: OnceLock<Vec<Measured>> = OnceLock::new();
    READS.get_or_init(|| {
        let list = cases()
            .into_iter()
            .filter(|case| {
                corpus::HELD_OUT.contains(&case.page) && GATE_PROFILES.contains(&case.profile.name)
            })
            .collect();
        measure_reads(list, &[false, true])
    })
}

#[test]
fn held_out_pages_read_through_the_public_api_within_the_error_ceilings() {
    let reads = gate_reads();
    for (profile, ceiling_without, ceiling_with) in GATE_CHAR_CEILING {
        let mean = |with_model: bool| {
            let found: Vec<&Measured> = reads
                .iter()
                .filter(|read| read.profile == profile && read.with_model == with_model)
                .collect();
            assert_eq!(found.len(), corpus::HELD_OUT.len());
            found.iter().map(|read| read.cer).sum::<f64>() / found.len() as f64
        };
        let (found_without, found_with) = (mean(false), mean(true));
        println!("held-out {profile:8} mean cer without {found_without:.4} with {found_with:.4}");
        assert!(
            found_without <= ceiling_without,
            "{profile}: {found_without} without the model"
        );
        assert!(
            found_with <= ceiling_with,
            "{profile}: {found_with} with the model"
        );
    }
    assert_eq!(GATE_PROFILES.len(), GATE_CHAR_CEILING.len());
}

fn small_page() -> GrayImage {
    let case = find_case("ko-minutes", "clean");
    let clean = case.load_clean(&pages_dir()).unwrap().image;
    GrayImage {
        width: clean.width,
        height: 1100,
        pixels: clean.pixels[..clean.width * 1100].to_vec(),
    }
}

fn streamed(image: &GrayImage, dpi: u32, options: &Options) -> Text {
    let mut reader = Reader::new(image.width, image.height, Some(dpi), options).unwrap();
    for row in image.pixels.chunks_exact(image.width) {
        reader.push_row(row).unwrap();
    }
    reader.finish().unwrap()
}

#[test]
fn streaming_rows_one_by_one_gives_the_text_of_the_whole_image() {
    let image = small_page();
    let options = Options::default();
    let whole = read_image(&image, 300, &options).unwrap();
    assert!(whole.lines.len() > 5);
    assert_eq!(streamed(&image, 300, &options), whole);
    let spec = crate::input::PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let mut engine = Engine::new().unwrap();
    let internal = crate::reader::page::read_page_with(
        &mut engine,
        spec,
        image.pixels.chunks_exact(image.width),
        ReadOptions {
            min_permille: options.min_permille,
            max_components: options.limits.max_components,
            ..ReadOptions::default()
        },
    )
    .unwrap();
    assert_eq!(internal, whole);
}

#[test]
fn an_unknown_resolution_reads_as_300_dpi() {
    let image = small_page();
    let options = Options::default();
    let unknown = read_gray(image.width, image.height, None, &image.pixels, &options).unwrap();
    assert_eq!(unknown, read_image(&image, 300, &options).unwrap());
}

#[test]
fn the_text_is_laid_out_in_input_pixels_with_confidences() {
    let image = small_page();
    let text = read_image(&image, 300, &Options::default()).unwrap();
    assert_eq!(text.rotation, 0);
    assert!(text.skew.abs() < 0.2);
    let mut last_top = f32::MIN;
    for line in &text.lines {
        let b = line.bounds;
        assert!(b.x0 >= -1.0 && b.y0 >= -1.0 && b.x1 > b.x0 && b.y1 > b.y0);
        assert!(b.x1 <= image.width as f32 + 1.0 && b.y1 <= image.height as f32 + 1.0);
        assert!(b.y0 >= last_top - 40.0, "reading order");
        last_top = b.y0;
        assert!(!line.words.is_empty());
        let joined: Vec<&str> = line.words.iter().map(|word| word.text.as_str()).collect();
        assert_eq!(line.text, joined.join(" "));
        let mut right = f32::MIN;
        for word in &line.words {
            let w = word.bounds;
            assert!(
                (0.2..=1.0).contains(&word.confidence),
                "{}",
                word.confidence
            );
            assert!(w.x1 > w.x0 && w.y1 > w.y0);
            assert!(w.x0 >= b.x0 - 2.0 && w.x1 <= b.x1 + 2.0);
            assert!(w.y0 >= b.y0 - 2.0 && w.y1 <= b.y1 + 2.0);
            assert!(w.x0 >= right - 1.0, "words run left to right");
            right = w.x1;
        }
    }
    let lines: Vec<&str> = text.lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(text.to_plain_string(), lines.join("\n"));
}

#[test]
fn a_higher_threshold_keeps_fewer_words_and_a_threshold_of_zero_keeps_all() {
    let image = small_page();
    let count = |threshold: f32| -> usize {
        let options = Options::default().min_confidence(threshold);
        read_image(&image, 300, &options)
            .unwrap()
            .lines
            .iter()
            .map(|line| line.words.len())
            .sum()
    };
    let (all, default, strict, nothing) = (count(0.0), count(0.2), count(0.6), count(1.0));
    println!("words {all} at 0, {default} at 0.2, {strict} at 0.6, {nothing} at 1");
    assert!(all >= default && default > strict && strict > nothing);
    assert_eq!(nothing, 0);
    assert_eq!(Options::default().min_permille, 200);
    assert_eq!(Options::default().min_confidence(7.0).min_permille, 1000);
    assert_eq!(Options::default().min_confidence(-1.0).min_permille, 0);
    assert_eq!(Options::default().min_confidence(f32::NAN).min_permille, 0);
}

#[test]
fn a_turned_or_skewed_page_reports_its_turn_and_tilt() {
    for (profile, rotation) in [("rot90", 270), ("rot180", 180), ("rot270", 90)] {
        let Some(case) = cases()
            .into_iter()
            .find(|case| case.page == "ko-minutes" && case.profile.name == profile)
        else {
            continue;
        };
        let (image, _) = image_of(&case);
        let text = read_image(&image, 300, &Options::default()).unwrap();
        assert_eq!(text.rotation, rotation, "{profile}");
        assert!(text.skew.abs() < 1.0, "{profile}: {}", text.skew);
    }
    let (image, _) = image_of(&find_case("ko-minutes", "rot5"));
    let text = read_image(&image, 300, &Options::default()).unwrap();
    assert_eq!(text.rotation, 0);
    assert!((text.skew - 5.0).abs() < 0.3, "{}", text.skew);
}

fn grid_page() -> GrayImage {
    let mut image = GrayImage::filled(800, 600, 255);
    for top in [100, 300, 500] {
        for y in top..top + 3 {
            for x in 100..700 {
                image.set(x, y, 0);
            }
        }
    }
    for left in [100, 400, 700] {
        for x in left..left + 3 {
            for y in 100..503 {
                image.set(x, y, 0);
            }
        }
    }
    image
}

#[test]
fn the_rules_of_a_table_are_found_in_input_pixels() {
    let image = grid_page();
    let text = read_image(&image, 300, &Options::default()).unwrap();
    assert!(text.lines.is_empty());
    let near = |a: f32, b: f32| (a - b).abs() <= 2.5;
    for top in [100.0, 300.0, 500.0] {
        let found = text.rules.iter().any(|rule| {
            rule.is_horizontal()
                && near(rule.y0, top + 1.5)
                && near(rule.y1, top + 1.5)
                && near(rule.x0.min(rule.x1), 100.0)
                && near(rule.x0.max(rule.x1), 703.0)
        });
        assert!(found, "horizontal rule at {top}: {:?}", text.rules);
    }
    for left in [100.0, 400.0, 700.0] {
        let found = text.rules.iter().any(|rule| {
            !rule.is_horizontal()
                && near(rule.x0, left + 1.5)
                && near(rule.x1, left + 1.5)
                && near(rule.y0.min(rule.y1), 100.0)
                && near(rule.y0.max(rule.y1), 503.0)
        });
        assert!(found, "vertical rule at {left}: {:?}", text.rules);
    }
}

#[test]
fn the_rules_of_a_scaled_page_are_in_the_pixels_of_the_input() {
    let image = grid_page();
    let text = read_image(&image, 600, &Options::default()).unwrap();
    let near = |a: f32, b: f32| (a - b).abs() <= 4.0;
    assert!(text.rules.iter().any(|rule| rule.is_horizontal()
        && near(rule.y0, 301.5)
        && near(rule.x0.max(rule.x1), 703.0)));
}

fn packed(image: &GrayImage, threshold: u8) -> (Vec<u8>, usize) {
    let stride = image.width.div_ceil(8);
    let mut rows = vec![0xFFu8; stride * image.height];
    for y in 0..image.height {
        for x in 0..image.width {
            if image.get(x, y) < threshold {
                rows[y * stride + x / 8] &= !(0x80 >> (x % 8));
            }
        }
    }
    (rows, stride)
}

fn read_packed(image: &GrayImage, dpi: u32) -> Text {
    let (rows, stride) = packed(image, 128);
    let mut reader =
        Reader::new(image.width, image.height, Some(dpi), &Options::default()).unwrap();
    for row in rows.chunks_exact(stride) {
        reader.push_bits(row).unwrap();
    }
    reader.finish().unwrap()
}

#[test]
fn packed_rows_of_a_clean_page_read_like_its_gray_rows() {
    for page in ["ko-minutes", "en-report", "ko-tables"] {
        let case = find_case(page, "clean");
        let (image, truth) = image_of(&case);
        let gray = read_image(&image, 300, &Options::default()).unwrap();
        let bits = read_packed(&image, 300);
        let (gray_cer, bits_cer) = (
            char_error_rate(&truth, &gray.to_plain_string()),
            char_error_rate(&truth, &bits.to_plain_string()),
        );
        println!("{page} gray {gray_cer:.4} packed {bits_cer:.4}");
        assert!(
            bits_cer <= gray_cer + 0.02,
            "{page}: {bits_cer} against {gray_cer}"
        );
        assert!(!bits.lines.is_empty());
    }
}

#[test]
fn a_pdf_style_row_with_zero_for_black_reads_like_the_gray_page() {
    let case = find_case("en-report", "clean");
    let (image, truth) = image_of(&case);
    let stride = image.width.div_ceil(8);
    let mut rows = vec![0xFFu8; stride * image.height];
    let mut black = 0;
    for y in 0..image.height {
        for x in 0..image.width {
            if image.get(x, y) < 128 {
                rows[y * stride + x / 8] &= !(0x80 >> (x % 8));
                black += 1;
            }
        }
    }
    assert!(black > 0);
    let zeros: usize = rows.iter().map(|byte| byte.count_zeros() as usize).sum();
    assert_eq!(zeros, black);
    let mut reader =
        Reader::new(image.width, image.height, Some(300), &Options::default()).unwrap();
    for row in rows.chunks_exact(stride) {
        reader.push_bits(row).unwrap();
    }
    let packed = reader.finish().unwrap();
    let gray = read_image(&image, 300, &Options::default()).unwrap();
    assert!(!gray.lines.is_empty());
    let (gray_cer, packed_cer) = (
        char_error_rate(&truth, &gray.to_plain_string()),
        char_error_rate(&truth, &packed.to_plain_string()),
    );
    assert!(
        packed_cer <= gray_cer + 0.01,
        "{packed_cer} against {gray_cer}"
    );
}

#[test]
fn an_all_ones_packed_page_is_white_at_every_resolution() {
    for dpi in [300, 150, 600] {
        let (width, height) = (400usize, 300usize);
        let row = vec![0xFFu8; width.div_ceil(8)];
        let mut reader = Reader::new(width, height, Some(dpi), &Options::default()).unwrap();
        for _ in 0..height {
            reader.push_bits(&row).unwrap();
        }
        let text = reader.finish().unwrap();
        assert!(text.lines.is_empty(), "{dpi}");
        assert_eq!(text.to_plain_string(), "");
    }
}

#[test]
fn the_default_pixel_limit_is_the_most_the_intake_accepts() {
    assert_eq!(Limits::default().max_pixels, crate::input::MAX_PIXELS);
    let over = crate::input::MAX_PIXELS as usize + 1;
    let kind = Reader::new(over, 1, Some(300), &Options::default());
    assert_eq!(kind_of(kind), ErrorKind::LimitExceeded);
}

fn resized(
    image: &GrayImage,
    pick: impl Fn(&GrayImage, usize, usize) -> u8,
    factor: Factor,
) -> GrayImage {
    let (width, height) = match factor {
        Factor::Double => (image.width * 2, image.height * 2),
        Factor::Half => (image.width / 2, image.height / 2),
    };
    let mut out = GrayImage::filled(width, height, 255);
    for y in 0..height {
        for x in 0..width {
            out.set(x, y, pick(image, x, y));
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Factor {
    Double,
    Half,
}

#[test]
fn packed_rows_at_other_resolutions_are_resampled_and_still_read() {
    let case = find_case("ko-report", "clean");
    let (clean, truth) = image_of(&case);
    let doubled = resized(
        &clean,
        |image, x, y| image.get(x / 2, y / 2),
        Factor::Double,
    );
    let halved = resized(
        &clean,
        |image, x, y| {
            let ink = (0..4).any(|k| image.get(2 * x + k % 2, 2 * y + k / 2) < 128);
            if ink { 0 } else { 255 }
        },
        Factor::Half,
    );
    let baseline = char_error_rate(&truth, &read_packed(&clean, 300).to_plain_string());
    for (image, dpi) in [(&doubled, 600), (&halved, 150)] {
        let found = char_error_rate(&truth, &read_packed(image, dpi).to_plain_string());
        println!("{dpi} dpi packed {found:.4} against {baseline:.4} at 300");
        assert!(found <= baseline + 0.03, "{dpi}: {found}");
    }
}

#[test]
fn packed_rows_at_a_resolution_the_stages_accept_are_the_page() {
    let image = dots(200, 100, 5, 20);
    let (rows, stride) = packed(&image, 128);
    let mut intake = crate::pipeline::Intake::new(crate::input::PageSpec {
        width: 200,
        height: 100,
        dpi: 300,
    })
    .unwrap();
    for row in rows.chunks_exact(stride) {
        intake.push_bits(row).unwrap();
    }
    let (page, _) = intake.finish().unwrap();
    for y in 0..100 {
        for x in 0..200 {
            assert_eq!(page.get(x, y), image.get(x, y) == 0, "{x},{y}");
        }
    }
}

fn kind_of(result: Result<impl std::fmt::Debug>) -> ErrorKind {
    result.unwrap_err().kind()
}

fn reader_of(width: usize, height: usize) -> Reader {
    Reader::new(width, height, Some(300), &Options::default()).unwrap()
}

#[test]
fn input_that_does_not_fit_the_declared_page_is_refused() {
    let options = Options::default();
    assert_eq!(
        kind_of(Reader::new(0, 10, Some(300), &options)),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind_of(Reader::new(10, 0, Some(300), &options)),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind_of(Reader::new(10, 10, Some(0), &options)),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind_of(read_gray(0, 0, None, &[], &options)),
        ErrorKind::InvalidInput
    );

    let mut reader = reader_of(10, 2);
    assert_eq!(kind_of(reader.push_row(&[0; 9])), ErrorKind::InvalidInput);
    assert_eq!(kind_of(reader.push_row(&[0; 10])), ErrorKind::InvalidInput);
    assert_eq!(kind_of(reader.finish()), ErrorKind::InvalidInput);

    let mut reader = reader_of(10, 2);
    reader.push_row(&[255; 10]).unwrap();
    reader.push_row(&[255; 10]).unwrap();
    assert_eq!(
        kind_of(reader.push_row(&[255; 10])),
        ErrorKind::InvalidInput
    );
    assert_eq!(kind_of(reader.finish()), ErrorKind::InvalidInput);

    let mut reader = reader_of(10, 3);
    reader.push_row(&[255; 10]).unwrap();
    assert_eq!(kind_of(reader.finish()), ErrorKind::InvalidInput);
    assert_eq!(kind_of(reader_of(10, 3).finish()), ErrorKind::InvalidInput);

    let mut reader = reader_of(10, 2);
    assert_eq!(kind_of(reader.push_bits(&[0; 1])), ErrorKind::InvalidInput);
    assert_eq!(kind_of(reader.push_bits(&[0; 2])), ErrorKind::InvalidInput);

    let mut reader = reader_of(10, 2);
    reader.push_bits(&[0; 2]).unwrap();
    assert_eq!(kind_of(reader.push_row(&[0; 10])), ErrorKind::InvalidInput);
    let mut reader = reader_of(10, 2);
    reader.push_row(&[0; 10]).unwrap();
    assert_eq!(kind_of(reader.push_bits(&[0; 2])), ErrorKind::InvalidInput);

    assert_eq!(
        kind_of(read_gray(10, 10, None, &[0; 99], &options)),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind_of(read_gray(10, 10, None, &[0; 101], &options)),
        ErrorKind::InvalidInput
    );
    assert_eq!(
        kind_of(read_gray(usize::MAX, 2, None, &[], &options)),
        ErrorKind::InvalidInput
    );
}

#[test]
fn an_error_ends_the_page() {
    let mut reader = reader_of(10, 4);
    let first = reader.push_row(&[0; 3]).unwrap_err();
    assert_eq!(reader.push_row(&[0; 10]).unwrap_err(), first);
    assert_eq!(reader.push_bits(&[0; 2]).unwrap_err(), first);
    assert_eq!(reader.finish().unwrap_err(), first);
}

#[test]
fn declared_sizes_that_no_input_could_fill_are_refused_without_allocating_them() {
    let options = Options::default();
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    for (width, height, dpi) in [
        (usize::MAX, usize::MAX, 300),
        (usize::MAX, 1, 300),
        (1, usize::MAX, 300),
        (1 << 40, 1 << 20, 300),
        (100_000, 10, 300),
        (10, 100_000, 300),
        (4000, 4000, 1),
        (10_000, 10_000, 1),
    ] {
        assert_eq!(
            kind_of(Reader::new(width, height, Some(dpi), &options)),
            ErrorKind::LimitExceeded,
            "{width}x{height} at {dpi}"
        );
    }
    let unlimited = Options::default().limits(Limits {
        max_pixels: u64::MAX,
        ..Limits::default()
    });
    for (width, height) in [(usize::MAX, usize::MAX), (1 << 40, 1), (1 << 17, 1 << 17)] {
        assert_eq!(
            kind_of(Reader::new(width, height, Some(300), &unlimited)),
            ErrorKind::LimitExceeded
        );
    }
    assert!(ALLOCATOR.thread_peak() - baseline < 1 << 20);
}

#[test]
fn extreme_resolutions_read_without_a_panic() {
    let image = dots(96, 64, 3, 12);
    for dpi in [
        1,
        2,
        72,
        199,
        200,
        300,
        301,
        600,
        4800,
        u32::MAX / 2,
        u32::MAX,
    ] {
        let result = read_gray(96, 64, Some(dpi), &image.pixels, &Options::default());
        if let Err(error) = result {
            assert_eq!(error.kind(), ErrorKind::LimitExceeded, "{dpi}");
        }
    }
    let one = read_gray(1, 1, Some(300), &[0], &Options::default()).unwrap();
    assert!(one.lines.is_empty());
}

#[test]
fn a_page_of_blank_black_or_noise_never_panics() {
    let options = Options::default();
    for level in [0u8, 255] {
        let page = GrayImage::filled(2480, 3508, level);
        let text = read_image(&page, 300, &options).unwrap();
        assert!(text.lines.is_empty());
    }
    let mut rng = SplitMix64::new(11);
    let mut noise = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut noise.pixels {
        *pixel = rng.below(256) as u8;
    }
    read_image(&noise, 300, &options).unwrap();
    for (width, height) in [(1, 500), (500, 1), (2, 2), (65, 3)] {
        let page = GrayImage::filled(width, height, 0);
        read_image(&page, 300, &options).unwrap();
    }
}

#[test]
fn the_work_limit_stops_a_page_while_its_rows_arrive_and_while_it_is_read() {
    let image = small_page();
    let tiny = Options::default().limits(Limits {
        max_work: 1000,
        ..Limits::default()
    });
    let mut reader = Reader::new(image.width, image.height, Some(300), &tiny).unwrap();
    let first = reader.push_row(&image.pixels[..image.width]);
    assert_eq!(first.unwrap_err().kind(), ErrorKind::LimitExceeded);

    let intake_work = (image.width * image.height) as u64 * 4;
    let reading = Options::default().limits(Limits {
        max_work: intake_work,
        ..Limits::default()
    });
    assert_eq!(
        kind_of(read_image(&image, 300, &reading)),
        ErrorKind::LimitExceeded
    );
    let enough = Options::default().limits(Limits {
        max_work: 100_000_000_000,
        ..Limits::default()
    });
    read_image(&image, 300, &enough).unwrap();
}

#[test]
fn the_pixel_and_component_limits_are_enforced() {
    let image = small_page();
    let few_pixels = Options::default().limits(Limits {
        max_pixels: (image.width * image.height - 1) as u64,
        ..Limits::default()
    });
    assert_eq!(
        kind_of(read_image(&image, 300, &few_pixels)),
        ErrorKind::LimitExceeded
    );
    let exact = Options::default().limits(Limits {
        max_pixels: (image.width * image.height) as u64,
        ..Limits::default()
    });
    read_image(&image, 300, &exact).unwrap();
    let few_components = Options::default().limits(Limits {
        max_components: 20,
        ..Limits::default()
    });
    let whole = read_image(&image, 300, &Options::default()).unwrap();
    let kept = read_image(&image, 300, &few_components).unwrap();
    assert!(kept.to_plain_string().len() < whole.to_plain_string().len());
}

#[test]
fn a_tiny_memory_limit_fails_before_the_page_is_held() {
    let image = small_page();
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    for bytes in [0, 1, 1000, 100_000, 500_000] {
        let options = Options::default().limits(Limits {
            max_memory_bytes: bytes,
            ..Limits::default()
        });
        let error = Reader::new(image.width, image.height, Some(300), &options).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::LimitExceeded);
    }
    assert!(ALLOCATOR.thread_peak() - baseline < 1 << 20);
}

fn heap_within(image: &GrayImage, dpi: u32, options: &Options) -> (Result<Text>, isize) {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let outcome =
        Reader::new(image.width, image.height, Some(dpi), options).and_then(|mut reader| {
            for row in image.pixels.chunks_exact(image.width) {
                reader.push_row(row)?;
            }
            reader.finish()
        });
    (outcome, ALLOCATOR.thread_peak() - baseline)
}

#[test]
fn the_heap_never_passes_the_memory_limit_whether_the_page_is_read_or_refused() {
    let mut rng = SplitMix64::new(3);
    let mut noise = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut noise.pixels {
        *pixel = rng.below(256) as u8;
    }
    let pages = [
        (
            image_of(&find_case("en-dense", "clean")).0,
            &[2usize, 4][..],
        ),
        (dots(2480, 3508, 3, 15), &[2]),
        (dotted_rows(6000, 1200, 40, 3, 5), &[1, 2, 3, 4]),
        (noise, &[1, 2, 12]),
    ];
    let mut read = 0;
    let mut refused = 0;
    for (page, limits) in pages.iter() {
        for &mebibytes in limits.iter() {
            let options = Options::default().limits(Limits {
                max_memory_bytes: mebibytes << 20,
                max_components: 1_000_000,
                ..Limits::default()
            });
            let (outcome, heap) = heap_within(page, 300, &options);
            match outcome {
                Ok(_) => read += 1,
                Err(error) => {
                    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
                    refused += 1;
                }
            }
            assert!(
                heap <= (mebibytes << 20) as isize,
                "{}x{} at {mebibytes} MiB used {heap}",
                page.width,
                page.height
            );
        }
    }
    println!("{read} reads and {refused} refusals stayed within their limits");
    assert!(read >= 3 && refused >= 2, "{read} {refused}");
}

#[test]
fn the_widest_page_with_one_dense_line_is_read_within_the_default_limits() {
    let image = dense_stripe_page(65_535, 610, 10, 3, 1);
    let (outcome, heap) = heap_within(&image, 300, &Options::default());
    let text = outcome.unwrap();
    println!("widest page heap {heap} lines {}", text.lines.len());
    assert!(heap <= HEAP_BOUND, "{heap}");
    assert_eq!(text.lines.len(), 1);
    assert!(text.lines[0].text.chars().count() > 8_000);
}

fn assert_heap(all: &[Measured]) {
    let worst = all.iter().map(|read| read.heap).max().unwrap();
    for read in all {
        assert!(read.heap <= HEAP_BOUND, "{}: {}", read.name, read.heap);
        assert!(
            read.lines > 0 || read.profile == "photo",
            "{}: no text",
            read.name
        );
    }
    println!("heap worst {worst} bytes over {} reads", all.len());
}

#[test]
fn the_public_api_stays_within_20_megabytes_on_a4_pages() {
    let photos = cases()
        .into_iter()
        .filter(|case| case.profile.name == "photo" && corpus::HELD_OUT.contains(&case.page))
        .collect();
    assert_heap(gate_reads());
    assert_heap(&measure_reads(photos, &[true]));
}

#[test]
#[ignore = "reads every A4 case, which takes minutes, run by hand in release"]
fn the_public_api_stays_within_20_megabytes_on_every_a4_case() {
    let list: Vec<EvalCase> = cases()
        .into_iter()
        .filter(|case| dpi_of(case) == 300)
        .collect();
    assert_heap(&measure_reads(list, &[true]));
}

fn truth_rects_and_dithered(level: u32, seed: u64) -> (Vec<corpus::Rect>, GrayImage) {
    let case = find_case("en-dense", "clean");
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    assert!(page.truth.lines.iter().all(|line| line.rect.y1 < 2300.0));
    let image = crate::testkit::dithered(&page.image, 740, 2300, 1000, level, seed);
    (page.truth.rects(), image)
}

fn recall_of(text: &Text, truth: &[corpus::Rect]) -> f64 {
    let predicted: Vec<corpus::Rect> = text
        .lines
        .iter()
        .map(|line| {
            let b = line.bounds;
            corpus::Rect::new(b.x0, b.y0, b.x1, b.y1)
        })
        .collect();
    corpus::line_recall(truth, &predicted)
}

#[test]
fn a_dithered_photo_on_a_text_page_costs_no_text_line_through_the_public_api() {
    let tight_components = Limits {
        max_components: 3000,
        ..Limits::default()
    };
    let tight_memory = Limits {
        max_memory_bytes: 4 << 20,
        ..Limits::default()
    };
    let cases = [(
        "random light",
        3,
        9,
        vec![Limits::default(), tight_components, tight_memory],
    )];
    for (name, level, seed, limits_list) in cases {
        let (truth, image) = truth_rects_and_dithered(level, seed);
        for limits in limits_list {
            let (components, memory) = (limits.max_components, limits.max_memory_bytes);
            let (outcome, heap) = heap_within(&image, 300, &Options::default().limits(limits));
            let recall = recall_of(&outcome.unwrap(), &truth);
            println!("dither {name:13} {components} {memory} recall {recall:.3} heap {heap}");
            assert!(
                recall >= 0.97,
                "{name} {components} {memory}: recall {recall}"
            );
            assert!(
                heap <= memory as isize,
                "{name} {components} {memory}: heap {heap}"
            );
        }
    }
}

#[test]
fn a_page_of_noise_is_read_from_its_largest_components_and_fails_only_without_memory() {
    let mut rng = SplitMix64::new(3);
    let mut noise = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut noise.pixels {
        *pixel = rng.below(256) as u8;
    }
    let (outcome, heap) = heap_within(&noise, 300, &Options::default());
    outcome.unwrap();
    assert!(heap <= HEAP_BOUND, "{heap}");
    let starved = Options::default().limits(Limits {
        max_memory_bytes: 1 << 20,
        ..Limits::default()
    });
    let error = heap_within(&noise, 300, &starved).0.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::LimitExceeded);
}

#[test]
#[ignore = "prints the lines where packed rows and gray rows read differently, run by hand"]
fn packed_against_gray_lines_by_hand() {
    let page = std::env::var("PAGE").unwrap_or("ko-minutes".into());
    let case = find_case(&page, "clean");
    let (image, _) = image_of(&case);
    let gray = read_image(&image, 300, &Options::default()).unwrap();
    let bits = read_packed(&image, 300);
    for (a, b) in gray.lines.iter().zip(&bits.lines) {
        if a.text != b.text {
            println!("gray   {}\npacked {}", a.text, b.text);
        }
    }
}

fn strip(image: &GrayImage, from: usize, to: usize) -> GrayImage {
    let (y0, y1) = (image.height * from / 8, image.height * to / 8);
    GrayImage {
        width: image.width,
        height: y1 - y0,
        pixels: image.pixels[y0 * image.width..y1 * image.width].to_vec(),
    }
}

#[test]
fn packed_upright_pages_stay_upright_whole_and_cut_to_a_few_lines() {
    let mut turned = Vec::new();
    for case in cases()
        .into_iter()
        .filter(|case| !case.is_held_out() && ["clean", "scan"].contains(&case.profile.name))
    {
        let (image, _) = image_of(&case);
        let parts = [
            (image.clone(), "whole"),
            (strip(&image, 0, 2), "top"),
            (strip(&image, 6, 8), "bottom"),
        ];
        for (part, name) in parts {
            let text = read_packed(&part, dpi_of(&case));
            if text.rotation != 0 && !text.lines.is_empty() {
                turned.push(format!(
                    "{}/{}/{name}: {}",
                    case.page, case.profile.name, text.rotation
                ));
            }
        }
    }
    assert!(turned.is_empty(), "{turned:?}");
}

fn cut_to_lines(page: &str, lines: usize) -> (GrayImage, u32) {
    let case = find_case(page, "clean");
    let clean = case.load_clean(&pages_dir()).unwrap();
    let built = case.build(&clean);
    let rects: Vec<_> = built
        .truth
        .lines
        .iter()
        .take(lines)
        .map(|line| line.rect)
        .collect();
    let top = rects.iter().map(|rect| rect.y0).fold(f32::MAX, f32::min);
    let bottom = rects.iter().map(|rect| rect.y1).fold(0.0, f32::max);
    let image = &built.image;
    let y0 = (top as usize).saturating_sub(40);
    let y1 = (bottom as usize + 40).min(image.height);
    let cut = GrayImage {
        width: image.width,
        height: y1 - y0,
        pixels: image.pixels[y0 * image.width..y1 * image.width].to_vec(),
    };
    (cut, dpi_of(&case))
}

fn turned_by(image: &GrayImage, degrees: f32) -> GrayImage {
    let page = corpus::Page {
        image: image.clone(),
        truth: corpus::Truth::default(),
    };
    Degradation::Rotate { degrees }.apply(&page, 1).image
}

struct ShortTurns {
    cases: usize,
    missed: Vec<String>,
    upright_turned: Vec<String>,
}

fn short_turns(pages: Vec<&'static str>) -> ShortTurns {
    let list = Mutex::new(pages);
    let found = Mutex::new(ShortTurns {
        cases: 0,
        missed: Vec::new(),
        upright_turned: Vec::new(),
    });
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let next = list.lock().unwrap().pop();
                    let Some(page) = next else {
                        break;
                    };
                    for lines in [2, 3, 4, 6] {
                        let (upright, dpi) = cut_to_lines(page, lines);
                        let gray_reference =
                            read_image(&upright, dpi, &Options::default()).unwrap();
                        let packed_reference = read_packed(&upright, dpi);
                        for (input, reference) in
                            [("gray", &gray_reference), ("packed", &packed_reference)]
                        {
                            if reference.rotation != 0 {
                                found
                                    .lock()
                                    .unwrap()
                                    .upright_turned
                                    .push(format!("{page}/{lines} lines/{input}"));
                            }
                        }
                        for degrees in [90.0, 180.0, 270.0] {
                            let image = turned_by(&upright, degrees);
                            let gray = read_image(&image, dpi, &Options::default()).unwrap();
                            let bits = read_packed(&image, dpi);
                            for (input, text, expected) in [
                                ("gray", &gray, &gray_reference),
                                ("packed", &bits, &packed_reference),
                            ] {
                                let mut found = found.lock().unwrap();
                                found.cases += 1;
                                if text.to_plain_string() != expected.to_plain_string() {
                                    found.missed.push(format!(
                                        "{page}/{lines} lines/{degrees}/{input}: rotation {}",
                                        text.rotation
                                    ));
                                }
                            }
                        }
                    }
                }
            });
        }
    });
    found.into_inner().unwrap()
}

#[test]
fn short_latin_pages_turned_by_a_half_or_a_quarter_are_detected() {
    let latin = tuning_pages()
        .into_iter()
        .filter(|page| page.starts_with("en-"))
        .collect();
    let found = short_turns(latin);
    assert!(
        found.upright_turned.is_empty(),
        "{:#?}",
        found.upright_turned
    );
    assert!(found.missed.is_empty(), "{:#?}", found.missed);
}

const SHORT_TURNS_MISSED_CEILING_PERCENT: usize = 32;

#[test]
fn short_tuning_pages_turned_by_a_half_or_a_quarter_are_mostly_detected() {
    let found = short_turns(tuning_pages());
    assert!(
        found.upright_turned.is_empty(),
        "{:#?}",
        found.upright_turned
    );
    let missed = found.missed.len() * 100 / found.cases;
    assert!(
        missed <= SHORT_TURNS_MISSED_CEILING_PERCENT,
        "{missed}% of {} missed: {:#?}",
        found.cases,
        found.missed
    );
}

#[test]
fn a_small_page_of_a_few_lines_turned_by_a_half_is_detected_at_300_dpi() {
    let (upright, dpi) = cut_to_lines("en-report", 4);
    let narrow = GrayImage {
        width: 1650,
        height: upright.height,
        pixels: upright
            .pixels
            .chunks_exact(upright.width)
            .flat_map(|row| row[..1650].iter().copied())
            .collect(),
    };
    let image = turned_by(&narrow, 180.0);
    let mut reader =
        Reader::new(image.width, image.height, Some(dpi), &Options::default()).unwrap();
    for row in image.pixels.chunks_exact(image.width) {
        reader.push_row(row).unwrap();
    }
    let text = reader.finish().unwrap();
    assert_eq!(text.rotation, 180);
}
