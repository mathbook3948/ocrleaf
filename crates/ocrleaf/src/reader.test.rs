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
use crate::pipeline;
use crate::reader::page::PAGE_SCRIPT_MASS;
use crate::reader::page::read_page;
use crate::reader::page::read_page_with;
use crate::text::Text;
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

fn read_case(reader: &mut Engine, case: &EvalCase, options: ReadOptions) -> (String, String) {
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
    (page.truth.text(), lines.to_plain_string())
}

#[test]
#[ignore = "prints the quality of one page, run by hand"]
fn one_page_by_hand() {
    let page = std::env::var("PAGE").unwrap_or("ko-report".into());
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let mut reader = Engine::new().unwrap();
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
            join: v[7],
            script: v[8],
            unseen: v[9],
        };
    }
    let case = find_case(&page, &profile);
    for language_model in [false, true] {
        let options = ReadOptions {
            language_model,
            orientation: true,
            ..ReadOptions::default()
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

fn read_pair(reader: &mut Engine, case: &EvalCase) -> Pair {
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
    let mut shown = crate::script::Tally::default();
    for line in &layout.lines {
        let Some((segmented, mut scored)) =
            reader.score_line(&mut budget, &bits, frame, line, scale)
        else {
            continue;
        };
        for (slot, language_model) in texts.iter_mut().zip([false, true]) {
            let options = ReadOptions {
                language_model,
                orientation: true,
                script_prior: shown.prior(PAGE_SCRIPT_MASS),
                ..ReadOptions::default()
            };
            slot.push(reader.decode_line(&segmented, &mut scored, options));
        }
        if let Some(text) = texts[1].last() {
            shown.add(text, 1000);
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
                let mut reader = Engine::new().unwrap();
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

fn tuning_pages() -> Vec<&'static str> {
    corpus::PAGES
        .iter()
        .copied()
        .filter(|page| !corpus::HELD_OUT.contains(page))
        .collect()
}

fn print_profile_means(rows: &[Row]) {
    let mut names: Vec<&str> = rows.iter().map(|row| row.profile).collect();
    names.sort();
    names.dedup();
    for name in names {
        let found: Vec<&Row> = rows.iter().filter(|row| row.profile == name).collect();
        println!(
            "profile {name:10} cer {:.4}/{:.4}  words {:.4}/{:.4}",
            mean(&found, |row| row.chars_without),
            mean(&found, |row| row.chars_with),
            mean(&found, |row| row.words_without),
            mean(&found, |row| row.words_with)
        );
    }
}

#[test]
#[ignore = "prints every tuning page under every profile, run by hand in release"]
fn the_full_table_of_page_quality() {
    let profiles: Vec<&str> = cases().iter().map(|case| case.profile.name).collect();
    let rows = measure_all(selected(&tuning_pages(), &profiles));
    print_table(&rows);
    print_profile_means(&rows);
}

#[test]
#[ignore = "prints the held-out pages under every profile, run once when the method changes are done"]
fn the_held_out_table_of_page_quality() {
    let profiles: Vec<&str> = cases().iter().map(|case| case.profile.name).collect();
    let rows = measure_all(selected(&corpus::HELD_OUT, &profiles));
    print_table(&rows);
    print_profile_means(&rows);
}

fn script_of(c: char) -> &'static str {
    match c as u32 {
        0xAC00..=0xD7AF | 0x1100..=0x11FF | 0x3130..=0x318F => "hangul",
        0x3040..=0x30FF => "kana",
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF | 0x3007 => "hanzi",
        0xFF10..=0xFF19 => "wide-digit",
        0xFF00..=0xFFEF | 0x3000..=0x303F => "wide-punct",
        _ if c.is_ascii_digit() => "digit",
        _ if c.is_alphabetic() => "latin",
        _ => "punct",
    }
}

#[derive(Default)]
struct Confusions {
    totals: std::collections::BTreeMap<&'static str, [usize; 4]>,
    pairs: std::collections::BTreeMap<(char, Option<char>), usize>,
    added: std::collections::BTreeMap<char, usize>,
}

impl Confusions {
    fn add(&mut self, truth: &str, text: &str) {
        for op in corpus::align(truth, text) {
            match op {
                corpus::EditOp::Keep(c) => self.totals.entry(script_of(c)).or_default()[0] += 1,
                corpus::EditOp::Replace(c, got) => {
                    self.totals.entry(script_of(c)).or_default()[1] += 1;
                    *self.pairs.entry((c, Some(got))).or_default() += 1;
                }
                corpus::EditOp::Drop(c) => {
                    self.totals.entry(script_of(c)).or_default()[2] += 1;
                    *self.pairs.entry((c, None)).or_default() += 1;
                }
                corpus::EditOp::Add(c) => {
                    self.totals.entry(script_of(c)).or_default()[3] += 1;
                    *self.added.entry(c).or_default() += 1;
                }
            }
        }
    }

    fn print(&self, label: &str, top: usize) {
        let errors: usize = self.totals.values().map(|t| t[1] + t[2] + t[3]).sum();
        println!("== {label}: {errors} edits");
        for (script, [kept, replaced, dropped, added]) in &self.totals {
            let truth = kept + replaced + dropped;
            println!(
                "   {script:11} truth {truth:6} correct {:6.2}% replaced {replaced:5} dropped {dropped:5} added {added:5}",
                100.0 * *kept as f64 / truth.max(1) as f64
            );
        }
        let mut pairs: Vec<_> = self.pairs.iter().collect();
        pairs.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let listed: Vec<String> = pairs
            .iter()
            .take(top)
            .map(|((truth, got), n)| match got {
                Some(got) => format!("{truth}>{got}:{n}"),
                None => format!("{truth}>drop:{n}"),
            })
            .collect();
        println!("   top confusions {}", listed.join(" "));
        let mut added: Vec<_> = self.added.iter().collect();
        added.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
        let listed: Vec<String> = added
            .iter()
            .take(top)
            .map(|(c, n)| format!("+{c}:{n}"))
            .collect();
        println!("   top insertions {}", listed.join(" "));
    }
}

#[test]
#[ignore = "prints decoded against truth characters per script on the tuning pages, run by hand in release"]
fn the_confusion_table_of_the_tuning_pages() {
    let profiles = ["clean", "scan", "scan150"];
    let rows = Mutex::new(Vec::new());
    let queue = Mutex::new(selected(&tuning_pages(), &profiles));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut reader = Engine::new().unwrap();
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let pair = read_pair(&mut reader, &case);
                    rows.lock()
                        .unwrap()
                        .push((case.profile.name, case.page, pair));
                }
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    for profile in profiles {
        let mut all = Confusions::default();
        let mut by_script: std::collections::BTreeMap<&str, Confusions> = Default::default();
        for (name, page, pair) in &rows {
            if *name != profile {
                continue;
            }
            all.add(&pair.truth, &pair.with);
            let group = match page.split('-').next().unwrap() {
                "ko" => "ko",
                "zh" => "zh",
                "ja" => "ja",
                _ => "en",
            };
            by_script
                .entry(group)
                .or_default()
                .add(&pair.truth, &pair.with);
        }
        all.print(&format!("{profile} all pages"), 40);
        for (group, found) in &by_script {
            found.print(&format!("{profile} {group} pages"), 25);
        }
    }
}

fn center_in_frame(glyph: &corpus::TruthChar, frame: Frame, scale: Scale) -> (f32, f32) {
    let r = glyph.rect;
    frame.to_frame(
        (r.x0 + r.x1) / 2.0 * scale.width as f32 / scale.input_width as f32,
        (r.y0 + r.y1) / 2.0 * scale.height as f32 / scale.input_height as f32,
    )
}

#[test]
#[ignore = "prints why truth characters are missing from the reading, run by hand in release"]
fn why_characters_drop() {
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let mut reader = Engine::new().unwrap();
    let mut tally: std::collections::BTreeMap<(&str, String), usize> = Default::default();
    for page in tuning_pages() {
        let case = find_case(page, &profile);
        let (image, _) = image_of(&case);
        let clean = case.load_clean(&pages_dir()).unwrap();
        let built = case.build(&clean);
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
        let mut budget = PageBudget::new();
        for line in &layout.lines {
            let Some((segmented, mut scored)) =
                reader.score_line(&mut budget, &bits, frame, line, scale)
            else {
                continue;
            };
            let (reading, _) = reader.read_scored(&segmented, &mut scored, ReadOptions::default());
            let weights = reader.weights(segmented.height);
            let fb = line.frame_box;
            for glyph in &built.truth.chars {
                let (cx, cy) = center_in_frame(glyph, frame, scale);
                if cx < fb.x0 || cx > fb.x1 || cy < fb.y0 - 2.0 || cy > fb.y1 + 2.0 {
                    continue;
                }
                let (cx, cy) = (cx as i32, cy as i32);
                let covered = reading
                    .chars
                    .iter()
                    .any(|(_, edge)| edge.x0 <= cx && cx < edge.x1);
                if covered {
                    continue;
                }
                let script = script_of(glyph.ch);
                let primitive = segmented
                    .primitives
                    .iter()
                    .position(|p| p.x0 <= cx && cx < p.x1 && p.y0 <= cy + 2 && cy - 2 < p.y1);
                let why = match primitive {
                    None => "no primitive".to_string(),
                    Some(index) => {
                        let item = scored
                            .iter()
                            .find(|item| {
                                item.edge.from as usize == index
                                    && item.edge.to as usize == index + 1
                            })
                            .unwrap();
                        match item.recognition.as_ref().filter(|r| r.len > 0) {
                            None => "no recognition".to_string(),
                            Some(recognition) => {
                                let best = weights.distance(recognition.shortlist[0].distance);
                                let ranked = item.ranked.items[0];
                                let ranked_best = weights.distance(ranked.distance);
                                if ranked_best > weights.reject() {
                                    let p = segmented.primitives[index];
                                    let held = built
                                        .truth
                                        .chars
                                        .iter()
                                        .filter(|g| {
                                            let (x, y) = center_in_frame(g, frame, scale);
                                            p.x0 as f32 <= x
                                                && x < p.x1 as f32
                                                && y >= fb.y0 - 2.0
                                                && y <= fb.y1 + 2.0
                                        })
                                        .count();
                                    if std::env::var("SHOW").is_ok_and(|v| v == script) {
                                        let t = reader.recognizer.templates();
                                        let show = |list: &[crate::recognizer::Candidate]| {
                                            list.iter()
                                                .map(|c| {
                                                    format!(
                                                        "{}:{}",
                                                        t.char_of(c.class as usize),
                                                        weights.distance(c.distance) * 10
                                                            / weights.reject()
                                                    )
                                                })
                                                .collect::<Vec<_>>()
                                                .join(" ")
                                        };
                                        println!(
                                            "{page} {:?} {}x{} shape {} ranked {}",
                                            glyph.ch,
                                            p.x1 - p.x0,
                                            p.y1 - p.y0,
                                            show(&recognition.shortlist[..4]),
                                            show(&item.ranked.items[..3])
                                        );
                                    }
                                    format!(
                                        "above reject, {held} truth characters in its primitive"
                                    )
                                } else {
                                    format!(
                                        "accepted but lost (shape {}, ranked {})",
                                        best * 10 / weights.reject().max(1),
                                        ranked_best * 10 / weights.reject().max(1)
                                    )
                                }
                            }
                        }
                    }
                };
                *tally.entry((script, why.clone())).or_default() += 1;
                if std::env::var("SHOW").is_ok_and(|v| v == script) {
                    println!("{} {:?} {why}", page, glyph.ch);
                }
            }
        }
    }
    for ((script, why), n) in tally {
        println!("{script:11} {n:5} {why}");
    }
}

#[test]
#[ignore = "prints the decoded characters that cover more than one truth character, run by hand in release"]
fn which_characters_merge() {
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let mut reader = Engine::new().unwrap();
    let mut tally: std::collections::BTreeMap<String, usize> = Default::default();
    let mut total = 0usize;
    for page in tuning_pages() {
        let case = find_case(page, &profile);
        let (image, _) = image_of(&case);
        let clean = case.load_clean(&pages_dir()).unwrap();
        let built = case.build(&clean);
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
        let mut budget = PageBudget::new();
        for line in &layout.lines {
            let Some((segmented, mut scored)) =
                reader.score_line(&mut budget, &bits, frame, line, scale)
            else {
                continue;
            };
            let (reading, _) = reader.read_scored(&segmented, &mut scored, ReadOptions::default());
            let fb = line.frame_box;
            let inside: Vec<_> = built
                .truth
                .chars
                .iter()
                .filter(|g| {
                    let (cx, cy) = center_in_frame(g, frame, scale);
                    cx >= fb.x0 && cx <= fb.x1 && cy >= fb.y0 - 2.0 && cy <= fb.y1 + 2.0
                })
                .collect();
            for (class, edge) in &reading.chars {
                let held: String = inside
                    .iter()
                    .filter(|g| {
                        let cx = center_in_frame(g, frame, scale).0 as i32;
                        edge.x0 <= cx && cx < edge.x1
                    })
                    .map(|g| g.ch)
                    .collect();
                if held.chars().count() >= 2 {
                    total += 1;
                    let got = reader.recognizer.templates().char_of(*class as usize);
                    *tally.entry(format!("{held}>{got}")).or_default() += 1;
                }
            }
        }
    }
    let mut list: Vec<_> = tally.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!("{total} merged edges");
    for (key, n) in list.iter().take(60) {
        print!("{key}:{n} ");
    }
    println!();
}

#[test]
#[ignore = "prints how the distance of a primitive separates glyphs from noise, run by hand in release"]
fn distance_of_glyphs_and_noise() {
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let mut reader = Engine::new().unwrap();
    let mut buckets = vec![[0usize; 3]; 24];
    for page in tuning_pages() {
        let case = find_case(page, &profile);
        let (image, _) = image_of(&case);
        let clean = case.load_clean(&pages_dir()).unwrap();
        let built = case.build(&clean);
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
        let mut budget = PageBudget::new();
        for line in &layout.lines {
            let Some((segmented, mut scored)) =
                reader.score_line(&mut budget, &bits, frame, line, scale)
            else {
                continue;
            };
            let _ = reader.read_scored(&segmented, &mut scored, ReadOptions::default());
            let weights = reader.weights(segmented.height);
            let fb = line.frame_box;
            let inside: Vec<(char, (f32, f32))> = built
                .truth
                .chars
                .iter()
                .map(|g| (g.ch, center_in_frame(g, frame, scale)))
                .filter(|(_, (cx, cy))| {
                    *cx >= fb.x0 && *cx <= fb.x1 && *cy >= fb.y0 - 2.0 && *cy <= fb.y1 + 2.0
                })
                .collect();
            for (index, primitive) in segmented.primitives.iter().enumerate() {
                let Some(item) = scored.iter().find(|item| {
                    item.edge.from as usize == index && item.edge.to as usize == index + 1
                }) else {
                    continue;
                };
                let Some(_) = item.recognition.as_ref().filter(|r| r.len > 0) else {
                    continue;
                };
                let held: Vec<char> = inside
                    .iter()
                    .filter(|(_, (cx, _))| {
                        primitive.x0 <= *cx as i32 && (*cx as i32) < primitive.x1
                    })
                    .map(|(c, _)| *c)
                    .collect();
                let ranked = item.ranked.items[0];
                let ratio =
                    (weights.distance(ranked.distance) * 8 / weights.reject().max(1)) as usize;
                let bucket = ratio.min(23);
                match held.len() {
                    0 => buckets[bucket][2] += 1,
                    1 => {
                        let right =
                            reader.recognizer.templates().char_of(ranked.class as usize) == held[0];
                        buckets[bucket][usize::from(!right)] += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    println!("distance/reject  right  wrong  noise");
    for (index, [right, wrong, noise]) in buckets.iter().enumerate() {
        println!(
            "{:5.2}-{:5.2}  {right:6} {wrong:6} {noise:6}",
            index as f64 / 8.0,
            (index + 1) as f64 / 8.0
        );
    }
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

#[test]
#[ignore = "prints how well spaces are placed between correct characters, run by hand in release"]
fn the_spacing_of_the_tuning_pages() {
    let profile = std::env::var("PROFILE").unwrap_or("clean".into());
    let queue = Mutex::new(selected(&tuning_pages(), &[profile.as_str()]));
    let rows = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let mut reader = Engine::new().unwrap();
                loop {
                    let next = queue.lock().unwrap().pop();
                    let Some(case) = next else {
                        break;
                    };
                    let pair = read_pair(&mut reader, &case);
                    rows.lock().unwrap().push((
                        case.page,
                        spacing_of(&pair.truth, &pair.with),
                        word_accuracy(&pair.truth, &pair.with),
                    ));
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|row| row.0);
    println!("page             spaces right  none right  missing  extra  words");
    for (page, found, words) in rows {
        println!(
            "{page:16} {:12} {:11} {:8} {:6} {:5.1}%",
            found.both,
            found.neither,
            found.missing,
            found.extra,
            100.0 * words
        );
    }
}

const TUNING_PROFILES: [&str; 2] = ["clean", "scan"];

fn tuning_rows() -> &'static Vec<Row> {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| measure_all(selected(&tuning_pages(), &TUNING_PROFILES)))
}

const TUNING_CHAR_CEILING: [(&str, f64); 2] = [("clean", 0.042), ("scan", 0.042)];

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
    work::take();
    read_turned(&mut Engine::new().unwrap(), image);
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
    for slot in 0..10 {
        for value in extremes {
            let mut reader = Engine::new().unwrap();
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
                join: fields[7],
                script: fields[8],
                unseen: fields[9],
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

fn splits_within_words(truth: &str, text: &str) -> usize {
    let letters: Vec<char> = truth.chars().filter(|c| !c.is_whitespace()).collect();
    let (want, got) = (spaces_after(truth), spaces_after(text));
    let (mut i, mut j, mut splits) = (0, 0, 0);
    let ops = corpus::align(truth, text);
    for (at, op) in ops.iter().enumerate() {
        match op {
            corpus::EditOp::Keep(_) => {
                let inside = letters[i].is_ascii_alphabetic()
                    && letters.get(i + 1).is_some_and(char::is_ascii_alphabetic)
                    && matches!(ops.get(at + 1), Some(corpus::EditOp::Keep(_)));
                splits += usize::from(inside && !want[i] && got[j]);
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
    splits
}

const LETTER_GAPS: [f32; 8] = [0.0, 0.05, 0.02, 0.12, 0.07, 0.14, 0.01, 0.09];
const SPACE_GAP: f32 = 0.5;
const SYNTHETIC_LINES: usize = 6;
const MARGIN: usize = 60;

struct Piece<'a> {
    image: &'a GrayImage,
    rect: corpus::Rect,
    drop: f32,
    em: f32,
}

fn lay_out(rows: &[Vec<Option<Piece>>]) -> GrayImage {
    let tallest = rows
        .iter()
        .flatten()
        .flatten()
        .map(|piece| piece.em)
        .fold(0.0, f32::max);
    let pitch = tallest as usize + MARGIN / 2;
    let mut page = GrayImage::filled(2600, MARGIN * 2 + pitch * rows.len(), 255);
    let mut gaps = LETTER_GAPS.iter().cycle();
    for (row, pieces) in rows.iter().enumerate() {
        let em = pieces
            .iter()
            .flatten()
            .map(|piece| piece.em)
            .fold(0.0, f32::max);
        let mut x = MARGIN;
        let mut previous_space = true;
        for piece in pieces {
            let Some(piece) = piece else {
                x += (SPACE_GAP * em) as usize;
                previous_space = true;
                continue;
            };
            if !previous_space {
                x += (gaps.next().unwrap() * em) as usize;
            }
            previous_space = false;
            let (x0, x1) = (piece.rect.x0 as usize, piece.rect.x1.ceil() as usize);
            let top = MARGIN + row * pitch + piece.drop as usize;
            for dy in 0..(piece.rect.y1.ceil() as usize - piece.rect.y0 as usize) {
                for dx in 0..x1 - x0 {
                    let level = piece.image.get(x0 + dx, piece.rect.y0 as usize + dy);
                    let (px, py) = (x + dx, top + dy);
                    page.set(px, py, page.get(px, py).min(level));
                }
            }
            x += x1 - x0;
        }
    }
    page
}

fn relaid_page(source: &str) -> (GrayImage, String) {
    let clean = find_case(source, "clean").load_clean(&pages_dir()).unwrap();
    let lines = &clean.truth.lines[..SYNTHETIC_LINES];
    let rows: Vec<Vec<Option<Piece>>> = lines
        .iter()
        .enumerate()
        .map(|(row, line)| {
            let mut chars = clean.truth.chars.iter().filter(|c| c.line == row);
            line.text
                .chars()
                .enumerate()
                .map(|(index, ch)| {
                    (ch != ' ').then(|| {
                        let glyph = chars.next().unwrap();
                        assert_eq!(glyph.index, index);
                        Piece {
                            image: &clean.image,
                            rect: glyph.rect,
                            drop: glyph.rect.y0 - line.rect.y0,
                            em: line.rect.y1 - line.rect.y0,
                        }
                    })
                })
                .collect()
        })
        .collect();
    let text: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    (lay_out(&rows), text.join("\n"))
}

fn composed_page(sources: &[&str], texts: &[&str]) -> (GrayImage, String) {
    let cleans: Vec<corpus::Page> = sources
        .iter()
        .map(|source| find_case(source, "clean").load_clean(&pages_dir()).unwrap())
        .collect();
    let piece_of = |ch: char| {
        cleans.iter().find_map(|clean| {
            let glyph = clean.truth.chars.iter().find(|c| {
                c.ch == ch && clean.truth.lines[c.line].kind != corpus::BlockKind::Title
            })?;
            let line = &clean.truth.lines[glyph.line];
            Some(Piece {
                image: &clean.image,
                rect: glyph.rect,
                drop: glyph.rect.y0 - line.rect.y0,
                em: line.rect.y1 - line.rect.y0,
            })
        })
    };
    let rows: Vec<Vec<Option<Piece>>> = texts
        .iter()
        .map(|text| {
            text.chars()
                .map(|ch| (ch != ' ').then(|| piece_of(ch).unwrap()))
                .collect()
        })
        .collect();
    (lay_out(&rows), texts.join("\n"))
}

const GRID_CELL: f32 = 0.95;
const SPACED_ADVANCE: f32 = 0.6;

fn loaded(sources: &[&str]) -> Vec<corpus::Page> {
    sources
        .iter()
        .map(|source| find_case(source, "clean").load_clean(&pages_dir()).unwrap())
        .collect()
}

fn glyph_piece(cleans: &[corpus::Page], ch: char) -> Piece<'_> {
    let ascii = match ch as u32 {
        0xFF10..=0xFF5A => char::from_u32(ch as u32 - 0xFEE0).unwrap(),
        _ => ch,
    };
    cleans
        .iter()
        .find_map(|clean| {
            let glyph = clean.truth.chars.iter().find(|c| {
                c.ch == ascii && clean.truth.lines[c.line].kind != corpus::BlockKind::Title
            })?;
            let line = &clean.truth.lines[glyph.line];
            Some(Piece {
                image: &clean.image,
                rect: glyph.rect,
                drop: glyph.rect.y0 - line.rect.y0,
                em: line.rect.y1 - line.rect.y0,
            })
        })
        .unwrap()
}

fn advanced_page(sources: &[&str], rows: &[Vec<(char, f32)>]) -> GrayImage {
    let cleans = loaded(sources);
    let pieces: Vec<Vec<(Piece, f32)>> = rows
        .iter()
        .map(|row| {
            row.iter()
                .map(|&(ch, advance)| (glyph_piece(&cleans, ch), advance))
                .collect()
        })
        .collect();
    lay_out_advanced(&pieces)
}

fn grid_page(sources: &[&str], texts: &[&str]) -> (GrayImage, String) {
    let rows: Vec<Vec<(char, f32)>> = texts
        .iter()
        .map(|text| text.chars().map(|ch| (ch, GRID_CELL)).collect())
        .collect();
    (advanced_page(sources, &rows), texts.join("\n"))
}

fn lay_out_advanced(rows: &[Vec<(Piece, f32)>]) -> GrayImage {
    let em = rows
        .iter()
        .flatten()
        .map(|(piece, _)| piece.em)
        .fold(0.0, f32::max);
    let pitch = em as usize + MARGIN / 2;
    let mut page = GrayImage::filled(2600, MARGIN * 2 + pitch * rows.len(), 255);
    for (row, pieces) in rows.iter().enumerate() {
        let mut start = MARGIN;
        for (piece, advance) in pieces {
            let cell = (em * advance) as usize;
            let (x0, x1) = (piece.rect.x0 as usize, piece.rect.x1.ceil() as usize);
            let left = start + cell.saturating_sub(x1 - x0) / 2;
            let top = MARGIN + row * pitch + piece.drop as usize;
            for dy in 0..(piece.rect.y1.ceil() as usize - piece.rect.y0 as usize) {
                for dx in 0..x1 - x0 {
                    let level = piece.image.get(x0 + dx, piece.rect.y0 as usize + dy);
                    let (px, py) = (left + dx, top + dy);
                    page.set(px, py, page.get(px, py).min(level));
                }
            }
            start += cell;
        }
    }
    page
}

const FULL_WIDTH_RUNS: [&str; 3] = ["午前２０２６年", "今月１２０円", "午後０１９時"];

#[test]
fn runs_of_full_width_digits_are_read_whole_at_ordinary_scan_resolutions() {
    let (image, _) = grid_page(&["ja-schedule"], &FULL_WIDTH_RUNS);
    for dpi in [200, 300] {
        let found = read_resampled(image.clone(), dpi);
        for run in ["２０２６", "１２０", "０１９"] {
            assert!(found.contains(run), "{run} at {dpi} dpi in {found}");
        }
    }
}

fn splits_at(source: &str, dpi: u32) -> usize {
    let (image, truth) = relaid_page(source);
    splits_within_words(&truth, &read_resampled(image, dpi))
}

fn read_resampled(image: GrayImage, dpi: u32) -> String {
    let page = corpus::Page {
        image,
        truth: Default::default(),
    };
    let resampled = Degradation::Downscale { dpi }.apply(&page, 0).image;
    let spec = PageSpec {
        width: resampled.width,
        height: resampled.height,
        dpi,
    };
    let mut reader = Engine::new().unwrap();
    let lines = read_page_with(
        &mut reader,
        spec,
        resampled.pixels.chunks_exact(resampled.width),
        ReadOptions::default(),
    )
    .unwrap();
    lines.to_plain_string()
}

#[test]
fn latin_words_stay_whole_at_every_resolution() {
    for page in ["en-report", "en-memo", "en-dense"] {
        for dpi in [150, 200, 300, 500] {
            assert_eq!(splits_at(page, dpi), 0, "{page} at {dpi} dpi");
        }
    }
}

const JAPANESE_WITH_NUMBERS: [&str; 2] = [
    "今月の受付は 12,500 円で、前年の 8 回です。",
    "午前 9:00 から午後 16:30 まで 18,000 円です。",
];

fn assert_spaces_kept(image: &GrayImage, truth: &str, dpis: &[u32]) {
    for &dpi in dpis {
        let found = spacing_of(truth, &read_resampled(image.clone(), dpi));
        assert_eq!((found.missing, found.extra), (0, 0), "{dpi} dpi");
    }
}

#[test]
fn spaces_around_numbers_in_japanese_survive_ordinary_scan_resolutions() {
    let (image, truth) = composed_page(&["ja-schedule"], &JAPANESE_WITH_NUMBERS);
    assert_spaces_kept(&image, &truth, &[150, 200, 300]);
}

const SPACED_RUNS: [&str; 2] = ["目次 2 0 2 6 年", "日本 S M A S T M"];

#[test]
fn runs_typed_with_spaces_between_ideographs_keep_their_spaces() {
    for text in SPACED_RUNS {
        let (image, truth) = composed_page(&["ja-schedule", "en-report"], &[text]);
        assert_spaces_kept(&image, &truth, &[150, 200, 300]);
    }
}

const NARROW_CELL_ADVANCE: f32 = 0.5;

#[test]
fn digits_in_a_table_cell_are_read_whole() {
    let cells = ["11", "17", "71"];
    let rows: Vec<Vec<(char, f32)>> = cells
        .iter()
        .map(|cell| cell.chars().map(|ch| (ch, NARROW_CELL_ADVANCE)).collect())
        .collect();
    let image = advanced_page(&["en-report"], &rows);
    for dpi in [150, 200, 300] {
        let found = read_resampled(image.clone(), dpi);
        assert_eq!(found.trim_end(), cells.join("\n"), "{dpi} dpi");
    }
}

const SPACED_DIGIT_ROW: &str = "1 7 1 7 1";

fn assert_pages_read(rows: &[&str], dpis: &[u32]) {
    let (image, truth) = composed_page(&["en-report"], rows);
    for &dpi in dpis {
        let found = read_resampled(image.clone(), dpi);
        assert_eq!(found.trim_end(), truth, "{dpi} dpi");
    }
}

#[test]
fn spaced_digits_alone_on_a_line_are_read_spaced_beside_a_line_of_words() {
    assert_pages_read(&[SHORT_WORD_LINES[0], SPACED_DIGIT_ROW], &[150, 200, 300]);
}

#[test]
fn spaced_digits_alone_on_a_line_are_read_spaced_above_a_line_of_words() {
    assert_pages_read(&[SPACED_DIGIT_ROW, SHORT_WORD_LINES[0]], &[150, 200, 300]);
}

#[test]
fn a_lone_cell_of_two_digits_stays_whole_beside_a_line_of_words() {
    assert_pages_read(&[SHORT_WORD_LINES[0], "11", "17", "71"], &[150, 200, 300]);
}

const SHORT_WORD_LINES: [&str; 4] = [
    "a small boat lay at the edge of the old mill pond",
    "an owl in a tall elm saw me and ran to a mat",
    "we all met at a mill on a hill at noon",
    "a man at a tall oak ate an oat cake",
];

#[test]
fn lines_of_short_words_keep_their_spaces_at_ordinary_scan_resolutions() {
    let (image, truth) = composed_page(&["en-report"], &SHORT_WORD_LINES);
    assert_spaces_kept(&image, &truth, &[150, 200, 300]);
}

const RENDERED_LINES: [&str; 4] = [
    "and the river valley in autumn was quiet and cold",
    "a small boat lay at the edge of the old mill pond",
    "I am at it; if a cat is in, we go up to it",
    "Wavy fjord jumps over lazy minimal illumination",
];

fn read_rendered_lines(dpi: u32) -> String {
    let path = pages_dir().join(format!("../renders/dejavu-serif-{dpi}.png"));
    let image = corpus::read_png(&path).unwrap();
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi,
    };
    let mut reader = Engine::new().unwrap();
    read_page_with(
        &mut reader,
        spec,
        image.pixels.chunks_exact(image.width),
        ReadOptions::default(),
    )
    .unwrap()
    .to_plain_string()
}

fn assert_rendered_lines_spaced(dpi: u32) {
    let found = spacing_of(&RENDERED_LINES.join("\n"), &read_rendered_lines(dpi));
    assert_eq!((found.missing, found.extra), (0, 0), "{dpi} dpi");
}

#[test]
fn rendered_lines_of_short_words_keep_their_spaces_at_150_dpi() {
    assert_rendered_lines_spaced(150);
}

#[test]
fn rendered_lines_of_short_words_keep_their_spaces_at_200_dpi() {
    assert_rendered_lines_spaced(200);
}

#[test]
fn rendered_lines_of_short_words_keep_their_spaces_at_300_dpi() {
    assert_rendered_lines_spaced(300);
}

fn is_full_width_alphanumeric(ch: char) -> bool {
    matches!(ch, '０'..='９' | 'Ａ'..='Ｚ' | 'ａ'..='ｚ')
}

const SPACED_LATIN: [&str; 3] = ["제목 A B C 입니다", "보고서 A B C 기준", "확인 R A M 설정"];

#[test]
fn latin_letters_typed_with_spaces_between_syllables_stay_ascii() {
    let sources = ["ko-mixed", "ko-terms"];
    for text in SPACED_LATIN {
        let (image, _) = composed_page(&sources, &[text]);
        for dpi in [150, 200, 300] {
            let found = read_resampled(image.clone(), dpi);
            assert!(!found.chars().any(is_full_width_alphanumeric), "{found}");
            let letters = |text: &str| {
                text.chars()
                    .filter(|ch| ch.is_ascii_uppercase())
                    .collect::<String>()
            };
            assert_eq!(letters(&found), letters(text), "{text} at {dpi} dpi");
        }
    }
}

#[test]
fn a_letter_run_on_the_grid_beside_syllables_keeps_every_letter() {
    let (image, _) = grid_page(
        &["ko-mixed", "ko-terms"],
        &["제목ＡＢＣ입니다", "보고서ＡＢＣ기준"],
    );
    for dpi in [150, 200, 300] {
        let found = read_resampled(image.clone(), dpi);
        assert_eq!(found.matches("ＡＢＣ").count(), 2, "{found} at {dpi} dpi");
    }
}

#[test]
fn a_run_of_letters_whose_end_stands_on_the_grid_is_in_one_form_whole() {
    let mut row: Vec<(char, f32)> = vec![('제', GRID_CELL), ('목', GRID_CELL)];
    for (at, ch) in "RAMCDS".chars().enumerate() {
        row.push((ch, if at < 2 { SPACED_ADVANCE } else { GRID_CELL }));
    }
    row.push(('입', GRID_CELL));
    row.push(('니', GRID_CELL));
    let image = advanced_page(&["ko-mixed", "ko-terms"], &[row]);
    for dpi in [150, 200, 300] {
        let found = read_resampled(image.clone(), dpi);
        let wide = found
            .chars()
            .filter(|&ch| is_full_width_alphanumeric(ch))
            .count();
        let narrow = found.chars().filter(|ch| ch.is_ascii_uppercase()).count();
        assert!(wide == 0 || narrow == 0, "{found} at {dpi} dpi");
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
