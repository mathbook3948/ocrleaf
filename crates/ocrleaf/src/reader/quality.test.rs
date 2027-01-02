use crate::budget::Governor;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::Instant;

use corpus::word_accuracy;

use super::*;
use crate::reader::page::PAGE_SCRIPT_MASS;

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
fn a_colon_in_a_korean_line_is_not_read_in_its_full_width_form() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-letter"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.contains("제출 내용: 개설 강좌 수(15개 이내)"),
        "{text}"
    );
    assert!(text.contains("교육지원과-1482"), "{text}");
    assert!(text.contains("18:00까지"), "{text}");
}

#[test]
fn a_short_cell_whose_first_syllable_is_two_pieces_reads_the_syllable() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-invoice"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.lines().any(|line| line.starts_with("케이블")),
        "{text}"
    );
}

#[test]
fn a_period_too_small_to_hold_a_shape_ends_its_sentence() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-minutes"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("승인이었습니다."), "{text}");
}

#[test]
fn a_comma_in_small_scanned_print_stays_a_comma() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-small"], &["scan"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("저장하고,"), "{text}");
}

#[test]
fn a_hiragana_ku_drawn_like_an_angle_bracket_reads_as_ku() {
    let mut reader = Engine::new().unwrap();
    for page in ["ja-notice", "ja-timetable"] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(!text.contains('\u{3008}'), "{text}");
    }
}

#[test]
fn a_syllable_rare_in_the_corpus_is_not_read_as_one_it_never_showed() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-mixed"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(!text.contains('\u{D5C0}'), "{text}");
    assert!(text.contains("처리했으며"), "{text}");
}

#[test]
fn kana_set_in_a_mincho_font_is_read_under_the_centroids_of_its_style() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ja-plan"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("町内会では、毎年春と秋に"), "{text}");
    assert!(text.contains("お越しください"), "{text}");
    assert!(text.contains("ールでお知らせします"), "{text}");
}

#[test]
fn small_print_scanned_at_150_dpi_keeps_the_gaps_between_its_letters() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-fine-print"], &["scan150"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.contains("In these terms, the Owner means the"),
        "{text}"
    );
    assert!(text.contains("The hire charge is due in full"), "{text}");
    assert!(
        text.contains("The Owner is not liable for any loss of profit"),
        "{text}"
    );
}

#[test]
fn small_print_scanned_at_200_dpi_keeps_the_gaps_between_its_letters() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-fine-print"], &["scan200"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.contains("In these terms, the Owner means the company that lets the equipment"),
        "{text}"
    );
    assert!(
        text.contains("The hire charge is due in full seven days before"),
        "{text}"
    );
    assert!(text.contains("These terms are governed by the"), "{text}");
}

#[test]
fn a_blurred_ku_is_not_read_as_an_angle_bracket() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ja-plan"], &["scan200"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("お持ちください"), "{text}");
    assert!(text.contains("ご歓談ください"), "{text}");
    assert!(text.contains("お問い合わせください"), "{text}");
    assert!(text.contains("よろしくお願い"), "{text}");
}

#[test]
fn a_word_that_ends_in_f_keeps_the_space_after_it() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-fine-print"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("final day of hire."), "{text}");
    assert!(text.contains("if the"), "{text}");
}

#[test]
fn a_mark_after_a_narrow_syllable_is_not_spaced_from_it() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("ko-small", "목적."),
        ("ko-invoice", "한빛시스템(주)"),
        ("ko-invoice", "6일(월)"),
        ("ko-letter", "알림."),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(
            text.split_whitespace().any(|word| word.contains(wanted)),
            "{page} {wanted}: {text}"
        );
    }
}

#[test]
fn letters_and_digits_in_a_korean_line_are_not_spaced_from_each_other() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("ko-terms", "38MB에서"),
        ("ko-terms", "SDK"),
        ("ko-terms", "4.1에서"),
        ("ko-terms", "2GB"),
        ("ko-invoice", "2,739,500원,"),
        ("ko-mixed", "1분기"),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(
            text.split_whitespace().any(|word| word.contains(wanted)),
            "{page} {wanted}: {text}"
        );
    }
}

#[test]
fn small_letters_on_a_tilted_page_are_not_read_as_one_wider_glyph() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-dense"], &["rot15"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.contains("taken from both banks and from the middle of the span"),
        "{text}"
    );
}

#[test]
fn the_short_last_line_of_a_paragraph_is_spaced_by_the_pitch_of_its_page() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-small"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("\n수 있습니다.\n"), "{text}");
    assert!(text.contains("\n겠습니다.\n"), "{text}");
}

#[test]
fn the_room_a_full_width_mark_leaves_in_its_cell_is_not_read_as_a_space() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("ja-notice", "中は、これらの"),
        ("zh-hans-forum", "星期日，图书角会举办"),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(text.contains(wanted), "{page}: {text}");
    }
}

#[test]
fn a_syllable_is_told_from_a_look_alike_past_its_two_nearest() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-small"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("이메일로 하실 수 있으며"), "{text}");
}

#[test]
fn a_han_character_is_told_from_a_look_alike_one_stroke_away() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("zh-hans-notice", "凌晨的访问量"),
        ("ja-plan", "お問い合わせ"),
        ("zh-hant-terms", "服務內容"),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(text.contains(wanted), "{page} {wanted}: {text}");
    }
}

#[test]
fn a_voiced_kana_keeps_its_voicing_mark_on_a_scan() {
    let mut reader = Engine::new().unwrap();
    for (page, profile, wanted) in [
        ("ja-plan", "scan", "軍手とごみ袋"),
        ("ja-notice", "scan200", "かどうかの確認"),
    ] {
        let case = &selected(&[page], &[profile])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(text.contains(wanted), "{page} {wanted}: {text}");
    }
}

#[test]
fn a_comma_in_the_middle_of_its_cell_is_read_on_a_page_of_traditional_chinese() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["zh-hant-terms"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    for wanted in ["程式的檔案、未經授權", "因系統維護、設備更新"] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
}

#[test]
fn a_blurred_letter_is_not_read_as_a_jamo_standing_alone() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [("ko-mixed", "메일 ops"), ("en-memo", "by Monday")] {
        let case = &selected(&[page], &["scan100"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(text.contains(wanted), "{page} {wanted}: {text}");
    }
}

#[test]
fn a_middle_dot_between_two_syllables_is_not_lost_into_a_syllable() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-official"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    for wanted in [
        "시\u{00B7}군\u{00B7}구립",
        "읍\u{00B7}면\u{00B7}동 작은",
        "대출\u{00B7}반납",
        "토\u{00B7}일요일",
    ] {
        assert!(text.contains(wanted), "{wanted}: {text}");
    }
}

#[test]
fn two_letters_that_touch_are_not_read_as_an_operator_inside_a_word() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-fine-print"], &["scan150"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("the company"), "{text}");
}

#[test]
fn a_stroke_on_a_chinese_page_is_not_read_as_a_kana() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["zh-hans-forum"], &["scan"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("活动中心一楼"), "{text}");
}

#[test]
fn a_kana_of_the_embedded_templates_is_a_character_of_japanese_alone() {
    let reader = Engine::new().unwrap();
    let templates = reader.recognizer.templates();
    let systems_of = |c: char| templates.systems()[templates.class_of(c).unwrap()];
    for kana in ['あ', 'ご', 'ア', 'ー'] {
        assert_eq!(systems_of(kana), 4, "{kana}");
    }
    assert_eq!(systems_of('\u{30FB}'), 0);
    assert_eq!(systems_of('一'), 7);
}

#[test]
fn a_word_broken_between_two_lines_is_read_with_the_line_above() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-report"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("사귀\n었다고 답하였습니다."), "{text}");
}

#[test]
fn a_two_digit_number_beside_syllables_is_not_spaced_inside() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["ko-minutes"], &["clean"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("제12차"), "{text}");
    assert!(text.contains("3월 12일"), "{text}");
}

#[test]
fn a_han_character_is_not_read_as_its_look_alike_of_another_writing_system() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("zh-hans-notice", "敬请谅解"),
        ("zh-hans-notice", "调整每月例行维护"),
        ("ja-timetable", "郷土の歴史"),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        let (_, text) = read_case(&mut reader, case, ReadOptions::default());
        assert!(text.contains(wanted), "{page} {wanted}: {text}");
    }
}

#[test]
fn a_word_after_a_word_that_ends_in_f_keeps_its_space() {
    let mut reader = Engine::new().unwrap();
    for (page, wanted) in [
        ("en-report", "one third of all requests"),
        ("en-report", "most of the"),
        ("en-fine-print", "of hire"),
    ] {
        let case = &selected(&[page], &["clean"])[0];
        for language_model in [false, true] {
            let options = ReadOptions {
                language_model,
                ..ReadOptions::default()
            };
            let (_, text) = read_case(&mut reader, case, options);
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(
                text.to_lowercase().contains(wanted),
                "{page} {wanted} {language_model}: {text}"
            );
        }
    }
}

#[test]
fn fine_print_on_a_tilted_page_keeps_its_small_letters() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-fine-print"], &["rot15"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(
        text.contains("the Hirer means the person or firm named on the order form, and the"),
        "{text}"
    );
}

#[test]
fn blurred_letters_are_not_read_as_one_wider_glyph() {
    let mut reader = Engine::new().unwrap();
    let case = &selected(&["en-memo"], &["scan100"])[0];
    let (_, text) = read_case(&mut reader, case, ReadOptions::default());
    assert!(text.contains("Site leads, Inventory, Dispatch"), "{text}");
    assert!(text.contains("1,240 pallet positions"), "{text}");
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
            relief: v[2],
            inner_gap: v[3],
            wide: v[4],
            space_gain: v[5],
            junk: v[6],
            join: v[7],
            script: v[8],
            unseen: v[9],
            model_join: v[10],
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

fn read_pair(reader: &mut Engine, case: &EvalCase) -> Pair {
    let (image, truth) = image_of(case);
    let spec = PageSpec {
        width: image.width,
        height: image.height,
        dpi: dpi_of(case),
    };
    let (bits, scale) = pipeline::binarize(spec, image.pixels.chunks_exact(image.width)).unwrap();
    let split = pipeline::find_components(&bits, scale);
    let (_, layout) = reader
        .choose_orientation(&mut Governor::unlimited(), &bits, &split, scale)
        .unwrap();
    let frame = layout_frame(&layout);
    let mut texts = [Vec::new(), Vec::new()];
    let mut budget = PageBudget::new();
    let mut systems = crate::script::Systems::default();
    let mut shown = crate::script::Tally::default();
    let mut ended = None;
    reader.gaps = PageGaps::default();
    for line in &layout.lines {
        let above = reader.above(ended, &line.frame_box);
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
                systems_seen: systems.prior(1, PAGE_SCRIPT_MASS),
                above,
                page_digits: reader.gaps.digits,
                ..ReadOptions::default()
            };
            slot.push(reader.decode_line(&segmented, &mut scored, options));
        }
        if let Some(text) = texts[1].last() {
            shown.add(text, 1000);
            let templates = reader.recognizer.templates();
            ended = text
                .chars()
                .last()
                .and_then(|last| templates.class_of(last))
                .map(|class| (line.frame_box, class as u32));
            for class in text.chars().filter_map(|c| templates.class_of(c)) {
                systems.add(templates.systems()[class]);
            }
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
