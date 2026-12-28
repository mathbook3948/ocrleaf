use super::*;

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
    read_render(&format!("dejavu-serif-{dpi}"), dpi)
}

fn read_render(name: &str, dpi: u32) -> String {
    let path = pages_dir().join(format!("../renders/{name}.png"));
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
fn a_jamo_that_labels_a_choice_is_read_by_itself() {
    let text = read_render("choices-nanum-gothic-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 6, "{text}");
    for (line, label) in lines[1..5].iter().zip(["ㄱ. ", "ㄴ. ", "ㄷ. ", "ㄹ. "]) {
        assert!(line.starts_with(label), "{label}: {text}");
    }
    assert!(lines[5].contains("ㄱ, ㄴ"), "{text}");
}

#[test]
fn an_operator_that_stands_between_spaces_is_read() {
    let text = read_render("operators-nanum-myeongjo-300", 300);
    assert!(text.contains("x ≤ 10"), "{text}");
    assert!(text.contains("y ≥ 3"), "{text}");
    assert!(text.contains("x ≠ y"), "{text}");
    assert!(text.contains("x ≤ 5 and y ≥ 2"), "{text}");
}

#[test]
fn an_arrow_and_an_operator_between_their_operands_are_read() {
    let text = read_render("operands-gowun-batang-300", 300);
    assert!(text.contains("A→B, x≤10, y≥2, x≠y"), "{text}");
    assert!(text.contains("and A→B holds"), "{text}");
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

#[test]
fn a_middle_dot_of_japanese_text_is_the_katakana_middle_dot() {
    let text = read_render("dots-mplus-1p-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[0].contains("\u{30FB}\u{5370}\u{5237}"), "{text}");
    assert!(lines[0].contains("\u{30FB}\u{73FE}\u{91D1}"), "{text}");
    assert!(lines[1].starts_with("\u{30FB}\u{30B3}\u{30D4}"), "{text}");
    assert!(lines[2].starts_with('\u{30FB}'), "{text}");
    assert_eq!(lines[2].matches('\u{30FB}').count(), 3, "{text}");
    assert!(
        lines[2].contains("Excel") && lines[2].contains("Word"),
        "{text}"
    );
    assert!(
        lines[3].contains("\u{30FB}\u{96FB}\u{8A71}\u{30FB}\u{7A93}\u{53E3}"),
        "{text}"
    );
    assert!(!text.contains(['\u{318D}', '\u{00B7}']), "{text}");
}

#[test]
fn a_long_vowel_mark_of_a_gothic_face_is_not_the_han_one() {
    let text = read_render("bars-zen-kaku-gothic-new-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(
        lines[0].starts_with("\u{30B3}\u{30D4}\u{30FC}\u{306F}\u{4E00}\u{679A}"),
        "{text}"
    );
    assert!(lines[1].starts_with("\u{30E1}\u{30FC}\u{30EB}"), "{text}");
    assert!(lines[2].starts_with("\u{30AB}\u{30FC}\u{30C9}"), "{text}");
    assert!(
        lines[2].contains("\u{4E00}\u{4EBA}\u{4E00}\u{679A}"),
        "{text}"
    );
    assert!(!text.contains('\u{FF0D}'), "{text}");
}

#[test]
fn a_han_one_of_a_chinese_gothic_page_is_no_long_vowel_mark() {
    let text = read_render("ones-noto-sans-sc-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].starts_with("\u{4E00}\u{3001}"), "{text}");
    assert!(lines[0].contains("\u{7B2C}\u{4E00}\u{4E2A}"), "{text}");
    assert!(lines[1].contains("\u{5341}\u{4E00}\u{9875}"), "{text}");
    assert_eq!(text.matches('\u{4E00}').count(), 6, "{text}");
    assert!(!text.contains(['\u{30FC}', '\u{FF0D}']), "{text}");
}

#[test]
fn a_long_hyphen_of_a_korean_serif_face_is_not_an_en_dash() {
    let text = read_render("hyphens-gowun-batang-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].contains("quality-team@example.org"), "{text}");
    assert!(lines[0].contains("02-555-0142"), "{text}");
    assert!(lines[1].contains("A-3"), "{text}");
    assert!(lines[2].contains("e-mail"), "{text}");
    assert!(!text.contains('\u{2013}'), "{text}");
}

#[test]
fn a_capital_i_of_a_sans_face_is_not_a_small_l_where_the_words_tell() {
    let text = read_render("stems-roboto-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with("Items in stock"), "{text}");
    assert!(lines[0].ends_with("small lamps."), "{text}");
    assert!(lines[1].contains("Italy sell"), "{text}");
    assert!(lines[2].starts_with("In all, I will"), "{text}");
}

#[test]
fn a_small_l_of_a_serif_face_is_not_a_capital_i_beside_one() {
    let text = read_render("stems-noto-serif-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines,
        [
            "Illinois is still ill, I told Bill.",
            "I will list all eleven lilies."
        ],
        "{text}"
    );
}

#[test]
fn a_line_of_numbers_between_few_syllables_keeps_the_word_spaces_its_page_shows() {
    let text = read_render("gaps-nanum-gothic-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert_eq!(
        lines[1],
        "\u{C804}\u{D654} 02-555-0102(\u{B0B4}\u{C120} 67), \u{D3C9}\u{C77C} 09:00~17:30 \u{C6B4}\u{C601}",
        "{text}"
    );
}

#[test]
fn a_heading_set_with_wide_letter_spacing_takes_no_spaces_from_its_page() {
    let text = read_render("tracking-nanum-gothic-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert_eq!(
        lines[1], "\u{C815}\u{AE30}\u{D68C}\u{C758}\u{B85D}",
        "{text}"
    );
}

#[test]
fn the_first_number_of_two_digits_on_a_korean_page_is_not_spaced_inside() {
    let text = read_render("date-gothic-a1-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[1].starts_with("\u{C77C}\u{C2DC}: 3\u{C6D4} 15\u{C77C}(\u{C6D4})"),
        "{text}"
    );
}

#[test]
fn the_polite_endings_of_a_korean_notice_keep_their_syllables() {
    let text = read_render("polite-nanum-myeongjo-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].ends_with("\u{C8FC}\u{C138}\u{C694}."), "{text}");
    assert!(lines[1].ends_with("\u{D558}\u{C138}\u{C694}."), "{text}");
    assert!(lines[2].ends_with("\u{B9C8}\u{C138}\u{C694}."), "{text}");
}

#[test]
fn a_page_of_one_line_that_leans_keeps_its_spaces() {
    let text = read_render("lean-nanum-myeongjo-300", 300);
    assert_eq!(text.lines().count(), 1, "{text}");
    assert_eq!(text.matches(' ').count(), 5, "{text}");
    assert!(
        text.contains("example.org \u{B610}\u{B294} \u{C804}\u{D654}\u{B85C}"),
        "{text}"
    );
}

#[test]
fn a_narrow_one_in_a_wide_digit_cell_is_not_spaced_from_the_digit_after_it() {
    let text = read_render("date-nanum-gothic-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(
        lines[1].starts_with("\u{C77C}\u{C2DC}: 3\u{C6D4} 15\u{C77C}(\u{C6D4})"),
        "{text}"
    );
}

#[test]
fn an_en_dash_of_a_range_stays_beside_the_hyphens_of_its_page() {
    let text = read_render("ranges-noto-serif-300", 300);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 5, "{text}");
    assert!(lines[0].contains("9:00\u{2013}17:00"), "{text}");
    assert!(lines[0].contains("12\u{2013}18"), "{text}");
    assert!(lines[1].contains("well-known co-op"), "{text}");
    assert!(lines[1].contains("02-555-0142"), "{text}");
    assert!(
        lines[2].contains("12\u{2013}18 are open 9\u{2013}5"),
        "{text}"
    );
    assert!(
        lines[3].contains("12\u{2013}18, 20\u{2013}25 and 31\u{2013}40"),
        "{text}"
    );
    assert!(
        lines[4].contains("5\u{2013}7; 8\u{2013}10; 11\u{2013}13"),
        "{text}"
    );
}
