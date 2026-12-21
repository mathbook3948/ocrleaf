use corpus::Degradation;
use corpus::EvalCase;
use corpus::GrayImage;
use corpus::SplitMix64;
use corpus::cases;
use corpus::char_error_rate;
use corpus::pages_dir;

use super::*;
use crate::ALLOCATOR;
use crate::pipeline;
use crate::reader::page::read_bits_with;
use crate::reader::page::read_page;
use crate::reader::page::read_page_with;
use crate::text::Text;
use crate::work;

#[path = "reader/quality.test.rs"]
mod quality;
#[path = "reader/synthetic.test.rs"]
mod synthetic;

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

fn tuning_pages() -> Vec<&'static str> {
    corpus::PAGES
        .iter()
        .copied()
        .filter(|page| !corpus::HELD_OUT.contains(page))
        .collect()
}

fn spaces_after(text: &str) -> Vec<bool> {
    let mut found: Vec<bool> = Vec::new();
    for c in text.chars() {
        if c.is_whitespace() {
            if let Some(last) = found.last_mut() {
                *last = true;
            }
        } else {
            found.push(false);
        }
    }
    found
}

#[derive(Default)]
struct Spacing {
    both: usize,
    neither: usize,
    missing: usize,
    extra: usize,
}

fn spacing_of(truth: &str, text: &str) -> Spacing {
    let (want, got) = (spaces_after(truth), spaces_after(text));
    let (mut i, mut j) = (0, 0);
    let mut found = Spacing::default();
    for op in corpus::align(truth, text) {
        match op {
            corpus::EditOp::Keep(_) => {
                match (want[i], got[j]) {
                    (true, true) => found.both += 1,
                    (false, false) => found.neither += 1,
                    (true, false) => found.missing += 1,
                    (false, true) => found.extra += 1,
                }
                i += 1;
                j += 1;
            }
            corpus::EditOp::Replace(..) => {
                i += 1;
                j += 1;
            }
            corpus::EditOp::Drop(_) => i += 1,
            corpus::EditOp::Add(_) => j += 1,
        }
    }
    found
}

fn turned_case(page: &'static str, degrees: f32) -> (GrayImage, String) {
    let case = find_case(page, "clean");
    let clean = case.load_clean(&pages_dir()).unwrap();
    let turned = Degradation::Rotate { degrees }.apply(&clean, 0);
    (turned.image, turned.truth.text())
}

fn read_turned(reader: &mut Engine, image: &GrayImage) -> String {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let lines = read_page_with(
        reader,
        spec,
        image.pixels.chunks_exact(image.width),
        ReadOptions::default(),
    )
    .unwrap();
    lines.to_plain_string()
}

#[test]
fn a_page_turned_a_quarter_a_half_or_three_quarters_reads_like_the_upright_page() {
    let mut reader = Engine::new().unwrap();
    for page in ["ko-minutes", "zh-hans-notice", "en-report", "ja-schedule"] {
        let (upright, truth) = turned_case(page, 0.0);
        let baseline = char_error_rate(&truth, &read_turned(&mut reader, &upright));
        for degrees in [90.0, 180.0, 270.0] {
            let (image, truth) = turned_case(page, degrees);
            let found = char_error_rate(&truth, &read_turned(&mut reader, &image));
            println!("{page:16} {degrees:5} cer {found:.4} upright {baseline:.4}");
            assert!(
                found <= baseline + 0.005,
                "{page} {degrees}: {found} against {baseline}"
            );
        }
    }
}

#[test]
fn the_boxes_of_a_turned_page_lie_inside_the_page_and_hold_the_lines() {
    let mut reader = Engine::new().unwrap();
    let (image, _) = turned_case("ko-minutes", 90.0);
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let lines = read_page_with(
        &mut reader,
        spec,
        image.pixels.chunks_exact(image.width),
        ReadOptions::default(),
    )
    .unwrap();
    assert!(lines.lines.len() > 10);
    for line in &lines.lines {
        let b = line.bounds;
        assert!(b.x0 >= -1.0 && b.y0 >= -1.0);
        assert!(b.x1 <= image.width as f32 + 1.0 && b.y1 <= image.height as f32 + 1.0);
        assert!(b.x1 > b.x0 && b.y1 > b.y0);
    }
}

fn tiled(clean: &GrayImage, columns: usize, rows: usize) -> GrayImage {
    let (tile_width, tile_height) = (clean.width / 2, clean.height / 2);
    let mut image = GrayImage::filled(tile_width * columns, tile_height * rows, 255);
    for y in 0..image.height {
        for x in 0..image.width {
            image.set(x, y, clean.get(x % tile_width, y % tile_height));
        }
    }
    image
}

fn work_of(image: &GrayImage) -> u64 {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let mut governor = Governor::unlimited();
    governor.begin();
    let (bits, scale) = pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    read_bits_with(
        &mut Engine::new().unwrap(),
        &bits,
        scale,
        ReadOptions::default(),
        &mut governor,
    )
    .unwrap();
    governor.work()
}

#[test]
fn the_work_of_a_full_read_grows_linearly_with_the_page() {
    for name in ["ko-two-columns", "en-report", "zh-hans-notice"] {
        let case = find_case(name, "clean");
        let clean = case.load_clean(&pages_dir()).unwrap().image;
        let (small, large) = (work_of(&tiled(&clean, 1, 1)), work_of(&tiled(&clean, 2, 2)));
        println!(
            "work {name:16} N {small} 4N {large} ratio {:.2}",
            large as f64 / small as f64
        );
        assert!(small > 0, "{name}: the counter saw no work");
        assert!(
            large <= 5 * small + 10_000,
            "{name}: {large} against {small}"
        );
        assert!(large >= 3 * small, "{name}: the counter missed the growth");
    }
}

fn survives(image: &GrayImage) -> Text {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let text = read_page(
        image.pixels.chunks_exact(image.width),
        image.width,
        image.height,
        300,
    )
    .unwrap();
    let peak = ALLOCATOR.thread_peak() - baseline;
    assert!(peak <= HEAP_BOUND, "peak {peak}");
    text
}

#[test]
fn hostile_pages_are_read_without_a_panic_and_within_the_heap_bound() {
    let mut rng = SplitMix64::new(11);
    let mut noise = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut noise.pixels {
        *pixel = rng.below(256) as u8;
    }
    survives(&noise);
    assert!(
        survives(&GrayImage::filled(2480, 3508, 255))
            .lines
            .is_empty()
    );
    assert!(survives(&GrayImage::filled(2480, 3508, 0)).lines.is_empty());
    survives(&GrayImage::filled(1, 1, 0));
    survives(&GrayImage::filled(1, 500, 0));
    survives(&GrayImage::filled(500, 1, 0));
    let mut stripes = GrayImage::filled(2480, 3508, 255);
    for y in 0..stripes.height {
        for x in 0..stripes.width {
            stripes.set(x, y, if (x / 3 + y / 40) % 2 == 0 { 0 } else { 255 });
        }
    }
    survives(&stripes);
}

#[test]
fn a_page_with_no_rows_is_refused() {
    let empty: [&[u8]; 0] = [];
    assert_eq!(
        read_page(empty, 100, 10, 300).unwrap_err(),
        ReadError::Stage(StageError::BadRows)
    );
    let none = GrayImage::filled(100, 0, 255);
    assert_eq!(
        read_page(none.pixels.chunks(100), 100, 0, 300).unwrap_err(),
        ReadError::Stage(StageError::InvalidPage)
    );
}

#[test]
fn the_embedded_bigram_file_belongs_to_the_embedded_templates() {
    let reader = Engine::new().unwrap();
    let templates = reader.recognizer.templates();
    assert_eq!(reader.bigrams.classes, templates.classes);
    let id = |c: char| templates.class_of(c).unwrap() as u32;
    let common = reader.bigrams.cost(id('t'), id('h'));
    let rare = reader.bigrams.cost(id('t'), id('q'));
    assert!(common < rare, "{common} {rare}");
    let common = reader.bigrams.cost(id('\u{D55C}'), id('\u{AD6D}'));
    let rare = reader.bigrams.cost(id('\u{D55C}'), id('\u{D799}'));
    assert!(common < rare, "{common} {rare}");
}

#[test]
fn bigram_files_for_other_templates_are_refused() {
    let recognizer = Recognizer::new().unwrap();
    let mut bytes = EMBEDDED.to_vec();
    bytes[12] ^= 1;
    assert_eq!(
        Engine::with_bigrams(recognizer, &bytes).unwrap_err(),
        ReadError::Bigrams(BigramError::Classes)
    );
}

fn small_page() -> GrayImage {
    let case = find_case("ko-minutes", "clean");
    let clean = case.load_clean(&pages_dir()).unwrap().image;
    GrayImage {
        width: clean.width,
        height: 700,
        pixels: clean.pixels[..clean.width * 700].to_vec(),
    }
}

#[test]
fn seeded_byte_flips_of_the_bigram_file_never_panic() {
    let image = small_page();
    let mut rng = SplitMix64::new(0xB1_6AA);
    let (mut accepted, mut refused) = (0, 0);
    for round in 0..40 {
        let mut bytes = EMBEDDED.to_vec();
        for _ in 0..1 + rng.below(4) {
            let at = match round % 3 {
                0 => rng.below(crate::bigram_file::HEADER_LEN as u32) as usize,
                1 => crate::bigram_file::HEADER_LEN + rng.below(60_000) as usize,
                _ => rng.below(bytes.len() as u32) as usize,
            };
            bytes[at] ^= 1 << rng.below(8);
        }
        let recognizer = Recognizer::new().unwrap();
        match Engine::with_bigrams(recognizer, &bytes) {
            Ok(mut reader) => {
                accepted += 1;
                read_turned(&mut reader, &image);
            }
            Err(_) => refused += 1,
        }
    }
    assert!(
        accepted > 0 && refused > 0,
        "{accepted} accepted, {refused} refused"
    );
}

#[test]
fn the_extremes_of_every_decoder_weight_run_without_overflow() {
    let image = small_page();
    let extremes = [0, crate::bigram_file::MAX_WEIGHT];
    for slot in 0..11 {
        for value in extremes {
            let mut reader = Engine::new().unwrap();
            let mut fields = reader.params.fields();
            fields[slot] = value;
            reader.params = crate::bigram_file::DecodeParams {
                lambda: fields[0],
                reject: fields[1],
                relief: fields[2],
                inner_gap: fields[3],
                wide: fields[4],
                space_gain: fields[5],
                junk: fields[6],
                join: fields[7],
                script: fields[8],
                unseen: fields[9],
                model_join: fields[10],
            };
            read_turned(&mut reader, &image);
        }
    }
}

#[test]
fn reading_a_page_twice_gives_the_same_text() {
    let image = small_page();
    let mut reader = Engine::new().unwrap();
    let first = read_turned(&mut reader, &image);
    let second = read_turned(&mut Engine::new().unwrap(), &image);
    assert_eq!(first, second);
    assert!(!first.is_empty());
}

#[test]
#[ignore = "scratch"]
fn scratch_heap_profile() {
    for name in ["en-dense", "ko-minutes"] {
        let case = find_case(name, "clean");
        let (image, _) = image_of(&case);
        let spec = PageSpec {
            width: image.width,
            height: image.height,
            dpi: 300,
        };
        let mark = |label: &str, base: isize| {
            println!(
                "{name} {label}: peak {} live {}",
                ALLOCATOR.thread_peak() - base,
                ALLOCATOR.thread_current() - base
            );
        };
        let base = ALLOCATOR.thread_current();
        ALLOCATOR.reset_thread_peak();
        let mut reader = Engine::new().unwrap();
        mark("reader", base);
        ALLOCATOR.reset_thread_peak();
        let (bits, scale) =
            pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
        mark("binarize", base);
        ALLOCATOR.reset_thread_peak();
        let split = pipeline::find_components(&bits, scale);
        mark("components", base);
        println!(
            "comps text {} art {}",
            split.text.len(),
            split.line_art.len()
        );
        ALLOCATOR.reset_thread_peak();
        let (_, layout) = reader.choose_orientation(&bits, &split, scale);
        mark("orient", base);
        let frame = layout_frame(&layout);
        ALLOCATOR.reset_thread_peak();
        let mut worst = 0;
        for line in &layout.lines {
            ALLOCATOR.reset_thread_peak();
            let b = ALLOCATOR.thread_current();
            reader.read_line(
                &bits,
                frame,
                line,
                scale,
                &mut PageBudget::new(),
                ReadOptions::default(),
            );
            worst = worst.max(ALLOCATOR.thread_peak() - b);
        }
        println!(
            "{name} worst line peak {worst} lines {}",
            layout.lines.len()
        );
        work::take();
        let _ = read_turned(&mut reader, &image);
        println!("{name} work {}", work::take());
    }
}

fn line_heaps(image: &GrayImage, dpi: u32) -> Vec<(isize, usize)> {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi,
    };
    let mut engine = Engine::new().unwrap();
    let (bits, scale) = pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    let split = pipeline::find_components(&bits, scale);
    let (_, layout) = engine.choose_orientation(&bits, &split, scale);
    let frame = layout_frame(&layout);
    let mut found = Vec::new();
    let mut budget = PageBudget::new();
    for line in &layout.lines {
        let mut governor = Governor::new(usize::MAX / 2, u64::MAX);
        let baseline = ALLOCATOR.thread_current();
        ALLOCATOR.reset_thread_peak();
        let sheet = Sheet {
            bits: &bits,
            frame,
            scale,
        };
        let (_, held) = engine
            .read_line_words(
                &mut governor,
                &mut budget,
                sheet,
                line,
                ReadOptions::default(),
            )
            .unwrap();
        governor.release(held);
        found.push((ALLOCATOR.thread_peak() - baseline, governor.peak()));
    }
    found
}

#[test]
fn the_bytes_charged_for_a_line_bound_its_heap() {
    let mut images = vec![
        (image_of(&find_case("en-dense", "clean")).0, 300),
        (image_of(&find_case("zh-hans-forum", "scan")).0, 300),
        (crate::testkit::dotted_rows(12000, 700, 60, 2, 4), 300),
        (crate::testkit::dotted_rows(6000, 400, 40, 3, 5), 300),
        (crate::testkit::dots(2480, 700, 3, 15), 300),
    ];
    let mut noise = GrayImage::filled(4000, 400, 255);
    let mut rng = SplitMix64::new(5);
    for pixel in &mut noise.pixels {
        *pixel = if rng.below(4) == 0 { 0 } else { 255 };
    }
    images.push((noise, 300));
    for (image, dpi) in &images {
        let heaps = line_heaps(image, *dpi);
        let worst = heaps.iter().map(|&(heap, _)| heap).max().unwrap_or(0);
        let tightest = heaps
            .iter()
            .map(|&(heap, charged)| charged as f64 / heap.max(1) as f64)
            .fold(f64::MAX, f64::min);
        println!(
            "{} lines, worst heap {worst}, least charged to heap ratio {tightest:.2}",
            heaps.len()
        );
        for (heap, charged) in heaps {
            assert!(
                heap as usize <= charged,
                "heap {heap} over charged {charged}"
            );
        }
    }
}

fn read_lines(reader: &mut Engine, image: &GrayImage) -> Vec<String> {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let options = ReadOptions {
        orientation: false,
        ..ReadOptions::default()
    };
    let text = read_page_with(
        reader,
        spec,
        image.pixels.chunks_exact(image.width),
        options,
    )
    .unwrap();
    text.lines.into_iter().map(|line| line.text).collect()
}

fn chars_of(lines: &[String]) -> usize {
    lines.iter().map(|line| line.chars().count()).sum()
}

#[test]
fn one_engine_reads_the_same_page_the_same_every_time() {
    let (image, _) = turned_case("en-report", 0.0);
    let mut engine = Engine::new().unwrap();
    let first = read_lines(&mut engine, &image);
    assert!(chars_of(&first) > 1000, "{}", chars_of(&first));
    for _ in 0..3 {
        assert_eq!(read_lines(&mut engine, &image), first);
    }
}

#[test]
fn noisy_lines_above_the_text_do_not_starve_the_lines_below() {
    let (image, _) = turned_case("en-report", 0.0);
    let baseline = read_lines(&mut Engine::new().unwrap(), &image);
    let (bands, pitch) = (24, 50);
    let shifted = bands * pitch;
    let mut moved = GrayImage::filled(image.width, image.height + shifted, 255);
    for y in 0..image.height {
        for x in 0..image.width {
            moved.set(x, y + shifted, image.get(x, y));
        }
    }
    for band in 0..bands {
        for y in 0..32 {
            for x in 100..image.width - 100 {
                let column = x % 14;
                if column < 10 && (!(3..=28).contains(&y) || !(3..=6).contains(&column)) {
                    moved.set(x, 20 + band * pitch + y, 0);
                }
            }
        }
    }
    let read = read_lines(&mut Engine::new().unwrap(), &moved);
    assert!(read.len() >= baseline.len() + bands / 2, "{}", read.len());
    let below = &read[read.len() - baseline.len()..];
    println!(
        "noisy lines {} real chars {} against {}",
        read.len() - baseline.len(),
        chars_of(below),
        chars_of(&baseline)
    );
    assert_eq!(below.len(), baseline.len());
    let drift = char_error_rate(&baseline.join("\n"), &below.join("\n"));
    println!("the lines below drift {drift:.4} from the baseline");
    assert!(drift <= 0.02, "{drift}");
}

#[test]
fn a_component_costs_less_than_the_bytes_charged_for_it() {
    let mut worst = 0.0f64;
    for step in [45usize, 30, 21, 16, 12, 9] {
        let image = crate::testkit::dots(2480, 3508, 3, step);
        let spec = PageSpec {
            width: image.width,
            height: image.height,
            dpi: 300,
        };
        let (bits, scale) =
            pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
        let mut engine = Engine::new().unwrap();
        let baseline = ALLOCATOR.thread_current();
        ALLOCATOR.reset_thread_peak();
        let split = pipeline::find_components_within(&bits, scale, usize::MAX);
        let _ = engine.choose_orientation(&bits, &split, scale);
        let peak = ALLOCATOR.thread_peak() - baseline;
        let comps = split.text.len() + split.line_art.len();
        let each = peak as f64 / comps as f64;
        println!("components {comps} peak {peak} per component {each:.0}");
        worst = worst.max(each);
    }
    assert!(worst <= COMPONENT_BYTES as f64, "{worst}");
    assert!(worst >= COMPONENT_BYTES as f64 * 0.6, "{worst}");
}

#[test]
fn the_widest_page_with_one_dense_stripe_line_stays_within_the_heap_bound() {
    let image = crate::testkit::dense_stripe_page(65_535, 610, 10, 3, 1);
    let lines = survives(&image).lines;
    println!(
        "widest page lines {} longest {}",
        lines.len(),
        lines
            .iter()
            .map(|l| l.text.chars().count())
            .max()
            .unwrap_or(0)
    );
    assert!(!lines.is_empty());
    assert!(lines.iter().any(|line| line.text.chars().count() > 8_000));
}

struct Lines {
    bits: BitPage,
    frame: Frame,
    scale: Scale,
    lines: Vec<Line>,
    truth: String,
}

fn prepared(page: &str) -> Lines {
    let case = find_case(page, "clean");
    let (image, truth) = image_of(&case);
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let (bits, scale) = pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    let split = pipeline::find_components(&bits, scale);
    let layout = pipeline::layout_of(&bits, &split, scale, 0, crate::lines::Bands::Join);
    Lines {
        frame: layout_frame(&layout),
        lines: layout.lines,
        bits,
        scale,
        truth,
    }
}

#[test]
fn reading_in_windows_gives_the_text_of_reading_a_line_whole() {
    let options = ReadOptions::default();
    for page in ["en-report", "ko-minutes", "zh-hans-notice"] {
        let mut reader = Engine::new().unwrap();
        let page_lines = prepared(page);
        let (mut whole, mut windowed) = (Vec::new(), Vec::new());
        for line in &page_lines.lines {
            let segmented = lattice::segment(
                &page_lines.bits,
                page_lines.frame,
                &line.frame_box,
                page_lines.scale,
            );
            if segmented.primitives.len() < 60 {
                continue;
            }
            let sheet = Sheet {
                bits: &page_lines.bits,
                frame: page_lines.frame,
                scale: page_lines.scale,
            };
            let mut governor = Governor::unlimited();
            let mut budget = PageBudget::new();
            let (mut scored, _) = reader
                .score_edges(
                    &mut governor,
                    &mut budget,
                    sheet.bits,
                    sheet.frame,
                    &segmented,
                )
                .unwrap();
            whole.push(reader.decode_line(&segmented, &mut scored, options));
            let words = reader
                .read_windows(
                    &mut governor,
                    &mut PageBudget::new(),
                    sheet,
                    &segmented,
                    options,
                    (160, 48),
                )
                .unwrap();
            let texts: Vec<String> = words.into_iter().map(|word| word.text).collect();
            windowed.push(texts.join(" "));
        }
        assert!(whole.len() > 5, "{page}: {}", whole.len());
        let (whole, windowed) = (whole.join("\n"), windowed.join("\n"));
        let rate = char_error_rate(&whole, &windowed);
        println!("{page:16} windowed against whole {rate:.4}");
        assert!(rate < 0.01, "{page}: {rate}");
    }
}

#[test]
fn a_page_over_the_budget_still_gives_text_for_every_line() {
    let options = ReadOptions::default();
    let mut reader = Engine::new().unwrap();
    let page = prepared("en-report");
    let (mut full, mut shapes) = (Vec::new(), Vec::new());
    for line in &page.lines {
        let mut budget = PageBudget::new();
        full.push(reader.read_line(
            &page.bits,
            page.frame,
            line,
            page.scale,
            &mut budget,
            options,
        ));
        let mut spent = PageBudget::new();
        spent.primitives = 0;
        spent.edges = 0;
        shapes.push(reader.read_line(
            &page.bits, page.frame, line, page.scale, &mut spent, options,
        ));
        assert_eq!(spent.primitives, 0);
    }
    let silent = full
        .iter()
        .zip(&shapes)
        .filter(|(full, shape)| !full.is_empty() && shape.is_empty())
        .count();
    assert_eq!(silent, 0);
    let rate = char_error_rate(&page.truth, &shapes.join("\n"));
    println!("shape-only cer {rate:.4}");
    assert!(rate < 0.5, "{rate}");
}

#[test]
fn a_page_with_more_primitives_than_the_budget_loses_no_line() {
    let mut reader = Engine::new().unwrap();
    let page = prepared("ko-minutes");
    let mut budget = PageBudget::new();
    budget.primitives = 200;
    let empty = page
        .lines
        .iter()
        .map(|line| {
            reader.read_line(
                &page.bits,
                page.frame,
                line,
                page.scale,
                &mut budget,
                ReadOptions::default(),
            )
        })
        .filter(|text| text.is_empty())
        .count();
    assert_eq!(empty, 0);
}

#[test]
#[ignore = "prints how many edges each primitive of a line has, run by hand"]
fn edges_per_primitive_by_page() {
    let mut reader = Engine::new().unwrap();
    for page in tuning_pages() {
        for profile in ["clean", "scan150"] {
            let case = find_case(page, profile);
            let (image, _) = image_of(&case);
            let spec = PageSpec {
                width: image.width,
                height: image.height,
                dpi: dpi_of(&case),
            };
            let (bits, scale) =
                pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
            let split = pipeline::find_components(&bits, scale);
            let (_, layout) = reader.choose_orientation(&bits, &split, scale);
            let frame = layout_frame(&layout);
            let mut ratios = Vec::new();
            for line in &layout.lines {
                let segmented = lattice::segment(&bits, frame, &line.frame_box, scale);
                let count = segmented.primitives.len();
                if count > 0 {
                    ratios.push(lattice::edges(&segmented, true).len() as f64 / count as f64);
                }
            }
            ratios.sort_by(f64::total_cmp);
            println!(
                "{page:16} {profile:8} median {:.2} p90 {:.2} max {:.2}",
                ratios[ratios.len() / 2],
                ratios[ratios.len() * 9 / 10],
                ratios[ratios.len() - 1]
            );
        }
    }
}

#[test]
#[ignore = "prints unigram costs of some classes, run by hand"]
fn unigram_costs_by_hand() {
    let reader = Engine::new().unwrap();
    let templates = reader.recognizer.templates();
    for c in [
        'e', 'a', 'z', '∞', '‱', '«', '¢', 'm', '丘', '毌', 'ò', 'ñ', '。', '〇', '一', '＿', 'ㅐ',
        '빻',
    ] {
        let class = templates.class_of(c).unwrap() as u32;
        println!(
            "{c} unigram {} backoff-cost {}",
            reader.bigrams.unigram_cost(class),
            reader.bigrams.cost(class, class)
        );
    }
    let mut histogram = [0usize; 17];
    for class in 0..templates.classes as u32 {
        histogram[(reader.bigrams.unigram_cost(class) / 16).min(16) as usize] += 1;
    }
    println!("{histogram:?}");
}

#[test]
fn the_engine_holds_no_more_heap_than_it_charges() {
    let charged = Engine::embedded_bytes().unwrap();
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let engine = Engine::new().unwrap();
    let held = ALLOCATOR.thread_current() - baseline;
    let peak = ALLOCATOR.thread_peak() - baseline;
    drop(engine);
    assert!(
        peak <= charged as isize,
        "the engine peaked at {peak} bytes but charges {charged}"
    );
    assert!(
        held * 10 >= charged as isize * 9,
        "the engine holds {held} bytes but charges {charged}"
    );
}

#[test]
fn a_skewed_page_of_small_print_keeps_its_orientation() {
    let mut reader = Engine::new().unwrap();
    for degrees in [0.0, 5.0, 15.0] {
        let (image, _) = turned_case("en-dense", degrees);
        let spec = PageSpec {
            width: image.width,
            height: image.height,
            dpi: 300,
        };
        let (bits, scale) =
            pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
        let split = pipeline::find_components(&bits, scale);
        let (quarter, _) = reader.choose_orientation(&bits, &split, scale);
        assert_eq!(quarter, 0, "{degrees} degrees");
    }
}

fn primitives(spans: &[(i32, i32)]) -> lattice::Segmented {
    lattice::Segmented {
        height: 42,
        primitives: spans
            .iter()
            .map(|&(x0, x1)| lattice::Primitive {
                x0,
                x1,
                y0: 0,
                y1: 42,
                forced: false,
            })
            .collect(),
    }
}

fn edge_over(from: u32, to: u32, segmented: &lattice::Segmented) -> lattice::Edge {
    let primitives = &segmented.primitives[from as usize..to as usize];
    lattice::Edge {
        from,
        to,
        x0: primitives[0].x0,
        x1: primitives[primitives.len() - 1].x1,
        y0: 0,
        y1: 42,
        gap_squared: 0,
    }
}

#[test]
fn an_edge_whose_crop_sets_aside_an_end_primitive_is_not_a_glyph() {
    let segmented = primitives(&[(391, 403), (403, 423), (423, 432), (435, 445), (445, 458)]);
    let ink = |x0, x1| InkBox {
        x0,
        y0: 0,
        x1,
        y1: 42,
    };
    assert!(covers_ends(
        &segmented,
        &edge_over(0, 3, &segmented),
        ink(391, 432)
    ));
    assert!(!covers_ends(
        &segmented,
        &edge_over(0, 5, &segmented),
        ink(391, 432)
    ));
    assert!(!covers_ends(
        &segmented,
        &edge_over(1, 5, &segmented),
        ink(424, 458)
    ));
    assert!(covers_ends(
        &segmented,
        &edge_over(3, 5, &segmented),
        ink(436, 450)
    ));
}

fn tables_of(reader: &mut Engine, image: &GrayImage) -> Vec<crate::Table> {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let options = ReadOptions {
        min_permille: crate::Options::default().min_permille,
        ..ReadOptions::default()
    };
    read_page_with(
        reader,
        spec,
        image.pixels.chunks_exact(image.width),
        options,
    )
    .unwrap()
    .tables
}

#[test]
fn a_ruled_table_is_rebuilt_on_a_turned_or_skewed_page_as_on_the_upright_one() {
    let mut reader = Engine::new().unwrap();
    let (upright, _) = turned_case("ja-timetable", 0.0);
    let tables = tables_of(&mut reader, &upright);
    assert_eq!(tables.len(), 2);
    let shape = |table: &crate::Table| (table.rows.len(), table.rows[0].len());
    assert_eq!(shape(&tables[0]), (6, 5));
    assert_eq!(
        tables[0].rows[0],
        ["曜日", "第一講座", "第二講座", "会場", "定員"]
    );
    for degrees in [90.0, 180.0, 270.0, 3.0] {
        let (image, _) = turned_case("ja-timetable", degrees);
        let turned = tables_of(&mut reader, &image);
        assert_eq!(turned.len(), 2, "{degrees}");
        assert_eq!(shape(&turned[0]), (6, 5), "{degrees}");
        assert_eq!(turned[0].rows[0], tables[0].rows[0], "{degrees}");
    }
}

#[test]
fn a_page_without_rules_has_no_table() {
    let mut reader = Engine::new().unwrap();
    let (image, _) = turned_case("ko-minutes", 0.0);
    assert!(tables_of(&mut reader, &image).is_empty());
}

#[test]
fn a_table_set_apart_by_white_space_alone_is_rebuilt_too() {
    let mut reader = Engine::new().unwrap();
    let image = find_case("ko-tables", "clean")
        .load_clean(&pages_dir())
        .unwrap()
        .image;
    let shapes: Vec<(usize, usize)> = tables_of(&mut reader, &image)
        .iter()
        .map(|table| (table.rows.len(), table.rows[0].len()))
        .collect();
    assert_eq!(shapes, [(5, 4), (5, 4)]);
}

#[test]
fn glyphs_that_agree_on_a_style_carry_it_and_one_glyph_or_a_split_line_does_not() {
    let mut one = StyleGain::default();
    one.add(900, 100);
    assert!(!one.agrees());
    let mut split = StyleGain::default();
    split.add(900, 100);
    split.add(100, 900);
    split.add(500, 400);
    assert!(!split.agrees());
    let mut agreed = StyleGain::default();
    agreed.add(900, 100);
    agreed.add(800, 300);
    assert!(agreed.agrees());
    let mut against = StyleGain::default();
    against.add(100, 900);
    against.add(300, 800);
    assert!(!against.agrees());
}

#[test]
fn the_style_of_a_line_of_any_length_is_judged_without_overflow() {
    let mut gain = StyleGain::default();
    for _ in 0..1_000_000 {
        gain.add(u32::MAX, 0);
    }
    assert!(gain.agrees());
    let mut loss = StyleGain::default();
    for _ in 0..1_000_000 {
        loss.add(0, u32::MAX);
    }
    assert!(!loss.agrees());
}
