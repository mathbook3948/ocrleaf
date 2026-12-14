use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

use corpus::Degradation;
use corpus::EvalCase;
use corpus::GrayImage;
use corpus::SplitMix64;
use corpus::cases;
use corpus::char_error_rate;
use corpus::pages_dir;
use corpus::word_accuracy;

use super::*;
use crate::ALLOCATOR;
use crate::work;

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

fn read_case(reader: &mut Reader, case: &EvalCase, options: ReadOptions) -> (String, String) {
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    let image = &page.image;
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: dpi_of(case),
    };
    let lines = read_page_with(
        reader,
        spec,
        image.pixels.chunks_exact(image.width),
        options,
    )
    .unwrap();
    let text: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    (page.truth.text(), text.join("\n"))
}

#[test]
#[ignore = "prints the quality of one page, run by hand"]
fn one_page_by_hand() {
    let page = std::env::var("PAGE").unwrap_or("ko-report".into());
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let mut reader = Reader::new().unwrap();
    if let Ok(text) = std::env::var("PARAMS") {
        let v: Vec<u32> = text.split(',').map(|s| s.parse().unwrap()).collect();
        reader.params = crate::bigram_file::DecodeParams {
            lambda: v[0],
            reject: v[1],
            edge: v[2],
            inner_gap: v[3],
            wide: v[4],
            space_gain: v[5],
            junk: v[6],
        };
    }
    let case = find_case(&page, &profile);
    for language_model in [false, true] {
        let options = ReadOptions {
            language_model,
            orientation: true,
        };
        let started = Instant::now();
        let (truth, text) = read_case(&mut reader, &case, options);
        println!(
            "{page}/{profile} lm={language_model} cer {:.4} words {:.4} in {:?}",
            char_error_rate(&truth, &text),
            word_accuracy(&truth, &text),
            started.elapsed()
        );
        if std::env::var("SHOW").is_ok() {
            println!("{text}");
        }
    }
}

struct Pair {
    truth: String,
    without: String,
    with: String,
}

fn image_of(case: &EvalCase) -> (GrayImage, String) {
    let clean = case.load_clean(&pages_dir()).unwrap();
    let page = case.build(&clean);
    (page.image, page.truth.text())
}

fn read_pair(reader: &mut Reader, case: &EvalCase) -> Pair {
    let (image, truth) = image_of(case);
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: dpi_of(case),
    };
    let (bits, scale) = pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    let split = pipeline::find_components(&bits, scale);
    let (_, layout) = reader.choose_orientation(&bits, &split, scale);
    let frame = layout_frame(&layout);
    let mut texts = [Vec::new(), Vec::new()];
    let mut budget = PageBudget::new();
    for line in &layout.lines {
        let Some((segmented, mut scored)) =
            reader.score_line(&bits, frame, line, scale, &mut budget)
        else {
            continue;
        };
        for (slot, language_model) in texts.iter_mut().zip([false, true]) {
            let options = ReadOptions {
                language_model,
                orientation: true,
            };
            slot.push(reader.decode_line(&segmented, &mut scored, options));
        }
    }
    let [without, with] = texts;
    Pair {
        truth,
        without: without.join("\n"),
        with: with.join("\n"),
    }
}

#[derive(Clone, Debug)]
struct Row {
    page: &'static str,
    profile: &'static str,
    held_out: bool,
    chars_without: f64,
    chars_with: f64,
    words_without: f64,
    words_with: f64,
}

fn measure_all(list: Vec<EvalCase>) -> Vec<Row> {
    let queue = Mutex::new(list);
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut reader = Reader::new().unwrap();
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let pair = read_pair(&mut reader, &case);
                    rows.lock().unwrap().push(Row {
                        page: case.page,
                        profile: case.profile.name,
                        held_out: case.is_held_out(),
                        chars_without: char_error_rate(&pair.truth, &pair.without),
                        chars_with: char_error_rate(&pair.truth, &pair.with),
                        words_without: word_accuracy(&pair.truth, &pair.without),
                        words_with: word_accuracy(&pair.truth, &pair.with),
                    });
                }
            });
        }
    });
    let mut all = rows.into_inner().unwrap();
    all.sort_by_key(|row| (row.profile, row.page));
    all
}

fn selected(pages: &[&str], profiles: &[&str]) -> Vec<EvalCase> {
    cases()
        .into_iter()
        .filter(|case| pages.contains(&case.page) && profiles.contains(&case.profile.name))
        .collect()
}

fn mean(rows: &[&Row], value: impl Fn(&Row) -> f64) -> f64 {
    rows.iter().map(|row| value(row)).sum::<f64>() / rows.len().max(1) as f64
}

fn print_table(rows: &[Row]) {
    println!("page             profile    held-out  cer off  cer on  words off  words on");
    for row in rows {
        println!(
            "{:16} {:10} {:8} {:7.2}% {:6.2}% {:9.2}% {:8.2}%",
            row.page,
            row.profile,
            row.held_out,
            100.0 * row.chars_without,
            100.0 * row.chars_with,
            100.0 * row.words_without,
            100.0 * row.words_with
        );
    }
}

fn held_out_pages() -> Vec<&'static str> {
    corpus::HELD_OUT.to_vec()
}

fn tuning_pages() -> Vec<&'static str> {
    corpus::PAGES
        .iter()
        .copied()
        .filter(|page| !corpus::HELD_OUT.contains(page))
        .collect()
}

const GATE_PROFILES: [&str; 5] = ["clean", "scan", "rot5", "scan150", "rot90"];
const GATE_CHAR_CEILING: [(&str, f64, f64); 5] = [
    ("clean", 0.0710, 0.0590),
    ("scan", 0.1010, 0.0760),
    ("rot5", 0.1260, 0.0950),
    ("scan150", 0.1240, 0.0990),
    ("rot90", 0.0710, 0.0590),
];

fn gate() -> &'static Vec<Row> {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| measure_all(selected(&held_out_pages(), &GATE_PROFILES)))
}

#[test]
fn held_out_pages_read_within_the_error_ceilings() {
    let rows = gate();
    print_table(rows);
    for (profile, ceiling_without, ceiling_with) in GATE_CHAR_CEILING {
        let found: Vec<&Row> = rows.iter().filter(|row| row.profile == profile).collect();
        assert_eq!(found.len(), 4);
        let (without, with) = (
            mean(&found, |row| row.chars_without),
            mean(&found, |row| row.chars_with),
        );
        println!("held-out {profile:8} mean cer without {without:.4} with {with:.4}");
        assert!(
            without <= ceiling_without,
            "{profile}: {without} without the model"
        );
        assert!(with <= ceiling_with, "{profile}: {with} with the model");
    }
}

#[test]
#[ignore = "prints every page under every profile, run by hand in release"]
fn the_full_table_of_page_quality() {
    let profiles: Vec<&str> = cases().iter().map(|case| case.profile.name).collect();
    let pages: Vec<&str> = corpus::PAGES.to_vec();
    let rows = measure_all(selected(&pages, &profiles));
    print_table(&rows);
    let mut names: Vec<&str> = profiles;
    names.sort();
    names.dedup();
    for name in names {
        let found: Vec<&Row> = rows.iter().filter(|row| row.profile == name).collect();
        let held: Vec<&Row> = found.iter().copied().filter(|row| row.held_out).collect();
        println!(
            "profile {name:10} all cer {:.4}/{:.4}  held-out cer {:.4}/{:.4}",
            mean(&found, |row| row.chars_without),
            mean(&found, |row| row.chars_with),
            mean(&held, |row| row.chars_without),
            mean(&held, |row| row.chars_with)
        );
    }
}

const TUNING_PROFILES: [&str; 2] = ["clean", "scan"];

fn tuning_rows() -> &'static Vec<Row> {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| measure_all(selected(&tuning_pages(), &TUNING_PROFILES)))
}

const TUNING_CHAR_CEILING: [(&str, f64); 2] = [("clean", 0.062), ("scan", 0.060)];

#[test]
fn tuning_pages_stay_within_their_error_ceilings() {
    let rows = tuning_rows();
    print_table(rows);
    for (profile, ceiling) in TUNING_CHAR_CEILING {
        let found: Vec<&Row> = rows.iter().filter(|row| row.profile == profile).collect();
        let with = mean(&found, |row| row.chars_with);
        println!("tuning {profile:8} mean cer with {with:.4}");
        assert!(with <= ceiling, "{profile}: {with}");
    }
}

fn turned_case(page: &'static str, degrees: f32) -> (GrayImage, String) {
    let case = find_case(page, "clean");
    let clean = case.load_clean(&pages_dir()).unwrap();
    let turned = Degradation::Rotate { degrees }.apply(&clean, 0);
    (turned.image, turned.truth.text())
}

fn read_turned(reader: &mut Reader, image: &GrayImage) -> String {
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
    let text: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    text.join("\n")
}

#[test]
fn a_page_turned_a_quarter_a_half_or_three_quarters_reads_like_the_upright_page() {
    let mut reader = Reader::new().unwrap();
    for page in ["ko-minutes", "zh-hans-notice", "en-report"] {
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
    let mut reader = Reader::new().unwrap();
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
    assert!(lines.len() > 10);
    for line in &lines {
        let b = line.bounds;
        assert!(b.x0 >= -1.0 && b.y0 >= -1.0);
        assert!(b.x1 <= image.width as f32 + 1.0 && b.y1 <= image.height as f32 + 1.0);
        assert!(b.x1 > b.x0 && b.y1 > b.y0);
    }
}

fn heap_of_read(case: &EvalCase) -> (isize, usize) {
    let (image, _) = image_of(case);
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let lines = read_page(
        image.pixels.chunks_exact(image.width),
        image.width,
        image.height,
        dpi_of(case),
    )
    .unwrap();
    (ALLOCATOR.thread_peak() - baseline, lines.len())
}

fn peaks(list: Vec<EvalCase>) -> Vec<(String, isize, usize)> {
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
                    let (peak, lines) = heap_of_read(&case);
                    found.lock().unwrap().push((case.name(), peak, lines));
                }
            });
        }
    });
    let mut all = found.into_inner().unwrap();
    all.sort();
    all
}

fn assert_heap(list: Vec<EvalCase>) {
    let all = peaks(list);
    let worst = all.iter().map(|entry| entry.1).max().unwrap();
    for (name, peak, lines) in &all {
        println!("heap {name:28} {peak:9} bytes {lines:4} lines");
        assert!(*peak <= HEAP_BOUND, "{name}: {peak}");
    }
    println!("heap worst {worst} bytes over {} cases", all.len());
}

#[test]
fn the_whole_engine_stays_within_20_megabytes_on_a4_pages() {
    let pages: Vec<&str> = corpus::PAGES.to_vec();
    assert_heap(selected(&pages, &["clean", "rot90", "photo"]));
}

#[test]
#[ignore = "reads every A4 case, which takes minutes, run by hand in release"]
fn the_whole_engine_stays_within_20_megabytes_on_every_a4_case() {
    let list: Vec<EvalCase> = cases()
        .into_iter()
        .filter(|case| dpi_of(case) == 300)
        .collect();
    assert_heap(list);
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
    work::take();
    read_turned(&mut Reader::new().unwrap(), image);
    work::take()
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
        assert!(
            large <= 5 * small + 10_000,
            "{name}: {large} against {small}"
        );
        assert!(large >= 3 * small, "{name}: the counter missed the growth");
    }
}

fn survives(image: &GrayImage) -> Vec<ReadLine> {
    let baseline = ALLOCATOR.thread_current();
    ALLOCATOR.reset_thread_peak();
    let lines = read_page(
        image.pixels.chunks_exact(image.width),
        image.width,
        image.height,
        300,
    )
    .unwrap();
    let peak = ALLOCATOR.thread_peak() - baseline;
    assert!(peak <= HEAP_BOUND, "peak {peak}");
    lines
}

#[test]
fn hostile_pages_are_read_without_a_panic_and_within_the_heap_bound() {
    let mut rng = SplitMix64::new(11);
    let mut noise = GrayImage::filled(2480, 3508, 255);
    for pixel in &mut noise.pixels {
        *pixel = rng.below(256) as u8;
    }
    survives(&noise);
    assert!(survives(&GrayImage::filled(2480, 3508, 255)).is_empty());
    assert!(survives(&GrayImage::filled(2480, 3508, 0)).is_empty());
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
    let reader = Reader::new().unwrap();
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
        Reader::with_bigrams(recognizer, &bytes).unwrap_err(),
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
        match Reader::with_bigrams(recognizer, &bytes) {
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
    for slot in 0..7 {
        for value in extremes {
            let mut reader = Reader::new().unwrap();
            let mut fields = reader.params.fields();
            fields[slot] = value;
            reader.params = crate::bigram_file::DecodeParams {
                lambda: fields[0],
                reject: fields[1],
                edge: fields[2],
                inner_gap: fields[3],
                wide: fields[4],
                space_gain: fields[5],
                junk: fields[6],
            };
            read_turned(&mut reader, &image);
        }
    }
}

#[test]
fn reading_a_page_twice_gives_the_same_text() {
    let image = small_page();
    let mut reader = Reader::new().unwrap();
    let first = read_turned(&mut reader, &image);
    let second = read_turned(&mut Reader::new().unwrap(), &image);
    assert_eq!(first, second);
    assert!(!first.is_empty());
}

fn read_lines(reader: &mut Reader, image: &GrayImage) -> Vec<ReadLine> {
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: 300,
    };
    let options = ReadOptions {
        language_model: true,
        orientation: false,
    };
    read_page_with(
        reader,
        spec,
        image.pixels.chunks_exact(image.width),
        options,
    )
    .unwrap()
}

#[test]
fn one_reader_reads_the_same_page_the_same_every_time() {
    let (image, _) = turned_case("en-report", 0.0);
    let mut reader = Reader::new().unwrap();
    let first = read_lines(&mut reader, &image);
    let chars: usize = first.iter().map(|line| line.text.chars().count()).sum();
    assert!(chars > 1000, "{chars}");
    for _ in 0..3 {
        assert_eq!(read_lines(&mut reader, &image), first);
    }
}

#[test]
fn noisy_lines_above_the_text_do_not_starve_the_lines_below() {
    let (mut image, _) = turned_case("en-report", 0.0);
    let baseline = read_lines(&mut Reader::new().unwrap(), &image);
    let bands = 24;
    let pitch = 50;
    let shifted = bands * pitch;
    let (width, height) = (image.width, image.height);
    let mut moved = GrayImage::filled(width, height + shifted, 255);
    for y in 0..height {
        for x in 0..width {
            moved.set(x, y + shifted, image.get(x, y));
        }
    }
    for band in 0..bands {
        for y in 0..32 {
            for x in 100..width - 100 {
                if x % 4 < 2 {
                    moved.set(x, 20 + band * pitch + y, 0);
                }
            }
        }
    }
    image = moved;
    let read = read_lines(&mut Reader::new().unwrap(), &image);
    assert!(read.len() >= baseline.len() + bands / 2, "{}", read.len());
    let below = &read[read.len() - baseline.len()..];
    let texts = |lines: &[ReadLine]| -> Vec<String> {
        lines.iter().map(|line| line.text.clone()).collect()
    };
    let (found, wanted) = (texts(below), texts(&baseline));
    let chars = |lines: &[String]| lines.iter().map(|line| line.chars().count()).sum::<usize>();
    println!(
        "noisy lines {} real chars {} against {}",
        read.len() - baseline.len(),
        chars(&found),
        chars(&wanted)
    );
    assert_eq!(found, wanted);
}

fn dense_stripe_page(width: usize, height: usize, bar: usize, ink: usize, gap: usize) -> GrayImage {
    let mut image = GrayImage::filled(width, height, 255);
    let top = height / 2 - bar / 2;
    for y in top..top + bar {
        for x in 0..width {
            if x % (ink + gap) < ink {
                image.set(x, y, 0);
            }
        }
    }
    image
}

#[test]
fn the_widest_page_with_one_dense_stripe_line_stays_within_the_heap_bound() {
    let image = dense_stripe_page(65_535, 610, 20, 2, 1);
    let lines = survives(&image);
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
    assert!(lines.iter().any(|line| line.text.chars().count() > 10_000));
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
    let layout = pipeline::layout_of(&bits, &split, scale, 0);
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
        let mut reader = Reader::new().unwrap();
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
            let mut budget = PageBudget::new();
            let mut scored =
                reader.score_edges(&page_lines.bits, page_lines.frame, &segmented, &mut budget);
            whole.push(reader.decode_line(&segmented, &mut scored, options));
            windowed.push(reader.read_windows(
                &page_lines.bits,
                page_lines.frame,
                &segmented,
                &mut PageBudget::new(),
                options,
                (160, 48),
            ));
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
    let mut reader = Reader::new().unwrap();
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
    let mut reader = Reader::new().unwrap();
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
