use super::*;
use crate::bigram_file::BigramData;
use crate::bigram_file::serialize;
use crate::recognizer::Candidate;
use crate::recognizer::InkBox;
use crate::recognizer::SHORTLIST;

const UNIT: u32 = 256;
const HEIGHT: i32 = 32;

fn weights() -> Weights {
    Weights {
        params: DecodeParams {
            lambda: 48,
            reject: 3200,
            edge: 0,
            inner_gap: 0,
            wide: 0,
            space_gain: 4096,
            junk: 0,
            join: 0,
            script: 0,
            unseen: 0,
        },
        unit_x256: UNIT,
        height: HEIGHT,
    }
}

fn scored(from: u32, to: u32, x0: i32, x1: i32, candidates: &[(u32, u32)]) -> Scored {
    let edge = Edge {
        from,
        to,
        x0,
        x1,
        y0: 0,
        y1: HEIGHT,
        gap_squared: 0,
    };
    let mut shortlist = [Candidate::default(); SHORTLIST];
    let mut ranked = Ranked {
        items: [Candidate::default(); crate::recognizer::OUTPUT],
        len: 0,
    };
    for (slot, &(class, distance)) in candidates.iter().enumerate() {
        let candidate = Candidate { class, distance };
        shortlist[slot] = candidate;
        ranked.items[slot] = candidate;
    }
    ranked.len = candidates.len();
    Scored {
        edge,
        recognition: (!candidates.is_empty()).then_some(Recognition {
            shortlist,
            len: candidates.len(),
            ink: InkBox::default(),
        }),
        ranked,
    }
}

fn bigrams(pairs: &[(u32, u32, u8)]) -> Vec<u8> {
    serialize(&BigramData {
        chars: "abcd".to_string(),
        bits: 12,
        step: 12,
        params: weights().params,
        unigrams: vec![100; 5],
        backoffs: vec![24; 5],
        entries: pairs.to_vec(),
    })
}

const GOOD: u32 = 100;

#[test]
fn distances_become_sixteenths_of_a_squared_deviation() {
    assert_eq!(weights().distance(UNIT * UNIT), 16 * 65_536);
    assert_eq!(weights().distance(0), 0);
}

#[test]
fn the_first_pass_takes_a_character_over_noise_and_reads_two_halves_as_one() {
    let items = [
        scored(0, 1, 0, 10, &[(0, GOOD)]),
        scored(1, 2, 12, 22, &[(1, GOOD)]),
        scored(0, 2, 0, 22, &[(2, GOOD * 5)]),
        scored(2, 3, 24, 34, &[]),
    ];
    let path = first_pass(&weights(), &[], &items, 3);
    assert_eq!(path, vec![0, 1]);
}

#[test]
fn a_joined_edge_wins_when_its_pieces_are_not_characters() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, 400_000)]),
        scored(1, 2, 12, 22, &[(1, 400_000)]),
        scored(0, 2, 0, 22, &[(2, GOOD)]),
    ];
    assert_eq!(first_pass(&weights(), &[], &items, 2), vec![2]);
}

fn path_at(positions: &[(i32, i32)]) -> (Vec<Scored>, Vec<usize>) {
    let items: Vec<Scored> = positions
        .iter()
        .enumerate()
        .map(|(at, &(x0, x1))| scored(at as u32, at as u32 + 1, x0, x1, &[(0, GOOD)]))
        .collect();
    let path = (0..items.len()).collect();
    (items, path)
}

#[test]
fn gaps_in_two_groups_give_a_word_gap_between_them() {
    let (items, path) = path_at(&[
        (0, 10),
        (12, 22),
        (24, 34),
        (46, 56),
        (58, 68),
        (70, 80),
        (92, 102),
    ]);
    let gap = word_gap_of(&items, &path).unwrap();
    assert!((3..=11).contains(&gap), "{gap}");
}

#[test]
fn a_lone_word_gap_among_uneven_letter_gaps_is_the_only_split() {
    let mut boxes = vec![(0, 10)];
    let mut x = 10;
    for step in [
        0, 3, 6, 2, 8, 1, 7, 3, 5, 0, 6, 2, 30, 4, 7, 1, 8, 3, 5, 2, 6, 0, 7,
    ] {
        boxes.push((x + step, x + step + 10));
        x += step + 10;
    }
    let (items, path) = path_at(&boxes);
    let gap = word_gap_of(&items, &path).unwrap();
    assert!((9..=29).contains(&gap), "{gap}");
}

#[test]
fn even_gaps_give_no_word_gap() {
    let (items, path) = path_at(&[(0, 10), (12, 22), (25, 35), (37, 47), (49, 59), (62, 72)]);
    assert_eq!(word_gap_of(&items, &path), None);
}

#[test]
fn a_few_gaps_use_a_fraction_of_the_height() {
    let (items, path) = path_at(&[(0, 10), (30, 40)]);
    assert_eq!(word_gap_of(&items, &path), Some(8));
    let (items, path) = path_at(&[(0, 10)]);
    assert_eq!(word_gap_of(&items, &path), None);
}

#[test]
fn one_outlier_gap_does_not_hide_the_word_gaps() {
    let (items, path) = path_at(&[
        (0, 10),
        (12, 22),
        (24, 34),
        (44, 54),
        (56, 66),
        (68, 78),
        (88, 98),
        (100, 110),
        (112, 122),
        (260, 270),
    ]);
    let gap = word_gap_of(&items, &path).unwrap();
    assert!((3..=9).contains(&gap), "{gap}");
}

fn word_gap_of(items: &[Scored], path: &[usize]) -> Option<i32> {
    spacing_of(items, path, HEIGHT, &[], [0; crate::script::KINDS]).word_gap
}

fn linker_with<'a>(
    bigrams: Option<&'a Bigrams<'a>>,
    word_gap: Option<i32>,
    space_gain: u32,
) -> Linker<'a> {
    Linker {
        bigrams,
        kinds: &[],
        spacing: Spacing::new(word_gap, 0, HEIGHT),
        space_gain,
        lambda: 48,
        script_weight: 0,
        unseen_weight: 0,
    }
}

fn linker<'a>(bigrams: Option<&'a Bigrams<'a>>, word_gap: Option<i32>) -> Linker<'a> {
    linker_with(bigrams, word_gap, 4096)
}

#[test]
fn without_a_language_model_a_gap_at_the_threshold_is_a_space() {
    let linker = linker(None, Some(8));
    assert_eq!(linker.link(0, 1, 7), (0, false));
    assert_eq!(linker.link(0, 1, 8), (0, true));
    assert_eq!(linker_with(None, None, 4096).link(0, 1, 400), (0, false));
}

#[test]
fn the_language_model_decides_near_the_threshold_and_the_gap_far_from_it() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let linker = linker(Some(&model), Some(8));
    assert!(!linker.link(0, 1, 8).1);
    assert!(linker.link(0, 1, 40).1);
    let bytes = bigrams(&[(0, 1, 15), (0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    assert!(linker_with(Some(&model), Some(8), 64).link(0, 1, 7).1);
    assert!(!linker_with(Some(&model), Some(8), 4096).link(0, 1, 7).1);
}

#[test]
fn without_word_gap_no_space_is_ever_put() {
    let bytes = bigrams(&[(0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let linker = linker(Some(&model), None);
    assert!(!linker.link(0, 1, 500).1);
}

#[test]
fn the_beam_takes_the_cheapest_candidates_without_a_model() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, GOOD), (1, GOOD + 100)]),
        scored(1, 2, 12, 22, &[(2, GOOD), (3, GOOD + 50)]),
    ];
    let reading = beam(&weights(), &linker(None, None), &items, 2);
    let classes: Vec<u32> = reading.chars.iter().map(|&(class, _)| class).collect();
    assert_eq!(classes, vec![0, 2]);
}

#[test]
fn the_language_model_can_turn_a_close_choice() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, GOOD)]),
        scored(1, 2, 12, 22, &[(2, GOOD), (1, GOOD + 20)]),
    ];
    let bytes = bigrams(&[(0, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let reading = beam(&weights(), &linker(Some(&model), None), &items, 2);
    let classes: Vec<u32> = reading.chars.iter().map(|&(class, _)| class).collect();
    assert_eq!(classes, vec![0, 1]);
    let plain = beam(&weights(), &linker(None, None), &items, 2);
    let classes: Vec<u32> = plain.chars.iter().map(|&(class, _)| class).collect();
    assert_eq!(classes, vec![0, 2]);
}

#[test]
fn a_candidate_past_the_rejection_threshold_is_never_taken() {
    let items = vec![scored(0, 1, 0, 10, &[(0, 4_000_000)])];
    let reading = beam(&weights(), &linker(None, None), &items, 1);
    assert!(reading.chars.is_empty());
}

#[test]
fn an_empty_lattice_reads_as_nothing() {
    let reading = beam(&weights(), &linker(None, None), &[], 0);
    assert!(reading.chars.is_empty());
}

#[test]
fn text_has_a_space_where_the_gap_calls_for_one() {
    let items = [
        scored(0, 1, 0, 10, &[(0, GOOD)]),
        scored(1, 2, 12, 22, &[(1, GOOD)]),
        scored(2, 3, 40, 50, &[(2, GOOD)]),
    ];
    let reading = Reading {
        chars: items
            .iter()
            .map(|item| (item.ranked.items[0].class, item.edge))
            .collect(),
        distances: Vec::new(),
    };
    let text = text_of(&reading, &linker(None, Some(8)), &|class| {
        char::from(b'a' + class as u8)
    });
    assert_eq!(text, "ab c");
}

const KINDS: [Kind; 10] = [
    Kind::Hangul,
    Kind::Hangul,
    Kind::Ideographic,
    Kind::Ideographic,
    Kind::Latin,
    Kind::Neutral,
    Kind::WideLetter,
    Kind::WideDigit,
    Kind::AsciiLetter,
    Kind::AsciiDigit,
];

fn kinded<'a>(spacing: Spacing) -> Linker<'a> {
    Linker {
        bigrams: None,
        kinds: &KINDS,
        spacing,
        space_gain: 4096,
        lambda: 48,
        script_weight: 0,
        unseen_weight: 0,
    }
}

fn path_of_class(class: u32, boxes: &[(i32, i32)]) -> (Vec<Scored>, Vec<usize>) {
    let items: Vec<Scored> = boxes
        .iter()
        .enumerate()
        .map(|(at, &(x0, x1))| scored(at as u32, at as u32 + 1, x0, x1, &[(class, GOOD)]))
        .collect();
    let path = (0..items.len()).collect();
    (items, path)
}

#[test]
fn syllables_are_spaced_by_their_pitch_and_not_by_their_ink() {
    let boxes = [
        (0, 30),
        (34, 62),
        (68, 94),
        (102, 128),
        (136, 160),
        (190, 218),
        (224, 252),
        (260, 288),
        (294, 322),
    ];
    let (items, path) = path_of_class(0, &boxes);
    let spacing = spacing_of(&items, &path, 40, &KINDS, [0; crate::script::KINDS]);
    assert!((30..=36).contains(&spacing.pitch), "{}", spacing.pitch);
    let linker = kinded(spacing);
    let tail = |at: usize| Tail {
        class: 0,
        x0: boxes[at].0,
        x1: boxes[at].1,
    };
    let spaced = |at: usize| {
        let gap = linker.gap(tail(at), 0, boxes[at + 1].0, boxes[at + 1].1);
        linker.link(0, 0, gap).1
    };
    let found: Vec<bool> = (0..boxes.len() - 1).map(spaced).collect();
    assert_eq!(
        found,
        vec![false, false, false, false, true, false, false, false]
    );
}

#[test]
fn ideographic_characters_are_spaced_only_across_a_full_width_gap() {
    let linker = kinded(Spacing::new(Some(6), 0, HEIGHT));
    assert!(!linker.link(2, 3, 12).1);
    assert!(!linker.link(2, 3, 20).1);
    assert!(linker.link(2, 3, 30).1);
    assert!(linker.link(4, 4, 8).1);
}

#[test]
fn gaps_between_ideographic_characters_do_not_make_a_word_gap() {
    let (items, path) = path_of_class(2, &[(0, 10), (12, 22), (24, 34), (46, 56), (58, 68)]);
    assert_eq!(
        spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]).word_gap,
        None
    );
}

#[test]
fn a_class_the_corpus_never_showed_costs_the_unseen_weight() {
    let mut data = BigramData {
        chars: "abcd".to_string(),
        bits: 12,
        step: 12,
        params: weights().params,
        unigrams: vec![100, 255, 100, 100, 100],
        backoffs: vec![24; 5],
        entries: Vec::new(),
    };
    data.params.unseen = 700;
    let bytes = serialize(&data);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let mut linker = linker(Some(&model), None);
    linker.unseen_weight = 700;
    assert_eq!(linker.script_cost(0), 0);
    assert_eq!(linker.script_cost(1), 700);
    linker.bigrams = None;
    assert_eq!(linker.script_cost(1), 0);
}

#[test]
fn the_script_of_a_class_costs_by_how_rare_it_is_in_the_line() {
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22), (24, 34), (36, 46)]);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]);
    assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Latin.index()]);
    let mut linker = kinded(spacing);
    linker.script_weight = 16;
    assert!(linker.script_cost(0) < linker.script_cost(4));
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22)]);
    assert_eq!(
        spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]).script,
        [0; crate::script::KINDS]
    );
}

#[test]
fn a_page_prior_gives_a_short_line_the_script_of_its_page() {
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22)]);
    let page = [0, 0, 40, 0];
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, page);
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Hangul.index()]);
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Ideographic.index()]);
}

#[test]
fn a_long_line_outweighs_a_small_page_prior() {
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22), (24, 34), (36, 46), (48, 58)]);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0, 0, 2, 0]);
    assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Latin.index()]);
}

#[test]
fn digits_and_marks_take_no_side_in_the_script_of_a_line() {
    let (items, path) = path_of_class(5, &[(0, 10), (12, 22), (24, 34), (36, 46)]);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [8, 0, 0, 0]);
    assert_eq!(spacing.script[Kind::Neutral.index()], 0);
    let (items, path) = path_of_class(4, &[(0, 10), (12, 22), (24, 34), (36, 46)]);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [8, 0, 0, 0]);
    assert!(spacing.script[Kind::Latin.index()] > spacing.script[Kind::Hangul.index()]);
}

#[test]
fn spaces_do_not_lift_the_letter_gap() {
    let gaps = [3, 3, 3, 3, 15, 15, 15, 16, 15];
    let (height, floor) = (27, 4);
    assert_eq!(letter_gap(&gaps, 0, height, floor), 3);
}

#[test]
fn a_line_with_no_small_gap_counts_its_letters_at_a_share_of_the_height() {
    assert_eq!(letter_gap(&[15, 16, 15], 0, 100, 12), 9);
}

const WIDE_LETTER: u32 = 6;
const WIDE_DIGIT: u32 = 7;

const LATIN_BOXES: [(i32, i32); 12] = [
    (0, 14),
    (16, 30),
    (32, 46),
    (58, 72),
    (74, 88),
    (90, 104),
    (116, 130),
    (132, 146),
    (148, 162),
    (174, 188),
    (190, 204),
    (206, 220),
];

const GRID_BOXES: [(i32, i32); 6] = [
    (4, 28),
    (36, 60),
    (68, 92),
    (100, 124),
    (132, 156),
    (164, 188),
];

#[test]
fn full_width_letters_off_the_grid_are_latin_letters_with_spaces_between_words() {
    let (items, path) = path_of_class(WIDE_LETTER, &LATIN_BOXES);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]);
    assert!(spacing.word_gap.is_some());
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Ideographic.index()]);
}

#[test]
fn full_width_letters_on_the_grid_are_ideographic_and_make_no_word_gap() {
    let (items, path) = path_of_class(WIDE_LETTER, &GRID_BOXES);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]);
    assert_eq!(spacing.word_gap, None);
    assert!(spacing.script[Kind::Ideographic.index()] < spacing.script[Kind::Latin.index()]);
}

#[test]
fn full_width_digits_off_the_grid_take_no_side_in_the_script_of_a_line() {
    let (items, path) = path_of_class(WIDE_DIGIT, &LATIN_BOXES);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [8, 0, 0, 0]);
    assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Ideographic.index()]);
    assert_eq!(
        spacing.script[Kind::Latin.index()],
        spacing.script[Kind::Ideographic.index()]
    );
}

#[test]
fn a_full_width_letter_beside_a_regular_neighbour_and_an_irregular_one_is_not_on_the_grid() {
    let (items, path) = path_of_class(WIDE_LETTER, &[(0, 24), (32, 56), (62, 76), (78, 92)]);
    let found = placed(&items, &path, &KINDS, HEIGHT);
    let kinds: Vec<Kind> = found.iter().map(|glyph| glyph.kind).collect();
    assert_eq!(
        kinds,
        vec![Kind::Ideographic, Kind::Latin, Kind::Latin, Kind::Latin]
    );
}

const ASCII_LETTER: u32 = 8;
const ASCII_DIGIT: u32 = 9;

fn wide_of(class: u32) -> Option<u32> {
    match class {
        ASCII_LETTER => Some(WIDE_LETTER),
        ASCII_DIGIT => Some(WIDE_DIGIT),
        _ => None,
    }
}

fn reading_of(classes: &[u32], boxes: &[(i32, i32)]) -> Reading {
    let chars = classes
        .iter()
        .zip(boxes)
        .map(|(&class, &(x0, x1))| {
            let edge = Edge {
                from: 0,
                to: 1,
                x0,
                x1,
                y0: 0,
                y1: HEIGHT,
                gap_squared: 0,
            };
            (class, edge)
        })
        .collect();
    Reading {
        chars,
        distances: vec![0; classes.len()],
    }
}

fn classes_of(reading: &Reading) -> Vec<u32> {
    reading.chars.iter().map(|&(class, _)| class).collect()
}

#[test]
fn ascii_letters_on_the_grid_make_no_word_gap() {
    let (items, path) = path_of_class(ASCII_LETTER, &GRID_BOXES);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]);
    assert_eq!(spacing.word_gap, None);
}

#[test]
fn ascii_letters_off_the_grid_are_latin_letters_with_spaces_between_words() {
    let (items, path) = path_of_class(ASCII_LETTER, &LATIN_BOXES);
    let spacing = spacing_of(&items, &path, HEIGHT, &KINDS, [0; crate::script::KINDS]);
    assert!(spacing.word_gap.is_some());
}

#[test]
fn ascii_letters_on_the_grid_still_vote_as_latin_letters() {
    let (items, path) = path_of_class(ASCII_LETTER, &GRID_BOXES);
    let found = placed(&items, &path, &KINDS, HEIGHT);
    assert!(found.iter().all(|glyph| glyph.kind == Kind::Ideographic));
    assert!(found.iter().all(|glyph| glyph.vote == Kind::Latin));
}

#[test]
fn a_lone_ascii_digit_beside_ideographs_stays_ascii() {
    let mut reading = reading_of(&[2, ASCII_DIGIT, 3], &[(4, 28), (36, 60), (68, 92)]);
    settle_grid(&mut reading, HEIGHT, &KINDS, &wide_of);
    assert_eq!(classes_of(&reading), vec![2, ASCII_DIGIT, 3]);
}

#[test]
fn ascii_letters_and_digits_on_the_grid_become_their_full_width_forms() {
    let mut reading = reading_of(
        &[2, ASCII_DIGIT, ASCII_DIGIT, 3, ASCII_LETTER, ASCII_LETTER],
        &GRID_BOXES,
    );
    settle_grid(&mut reading, HEIGHT, &KINDS, &wide_of);
    assert_eq!(
        classes_of(&reading),
        vec![2, WIDE_DIGIT, WIDE_DIGIT, 3, WIDE_LETTER, WIDE_LETTER]
    );
}

#[test]
fn ascii_letters_in_a_latin_line_stay_ascii() {
    let classes = [ASCII_LETTER; 12];
    let mut reading = reading_of(&classes, &LATIN_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, &wide_of);
    assert_eq!(classes_of(&reading), classes.to_vec());
}

#[test]
fn a_form_with_no_full_width_twin_stays_as_it_is() {
    let mut reading = reading_of(&[ASCII_LETTER; 6], &GRID_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, &|_| None);
    assert_eq!(classes_of(&reading), vec![ASCII_LETTER; 6]);
}

#[test]
fn a_settled_run_is_not_spaced_across_its_grid() {
    let mut reading = reading_of(&[ASCII_LETTER; 6], &GRID_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, &wide_of);
    let linker = kinded(Spacing::new(Some(4), 0, HEIGHT));
    let text = text_of(&reading, &linker, &|class| char::from(b'a' + class as u8));
    assert_eq!(text, "gggggg");
}

fn path_of_classes(glyphs: &[(u32, i32, i32)]) -> (Vec<Scored>, Vec<usize>) {
    let items: Vec<Scored> = glyphs
        .iter()
        .enumerate()
        .map(|(at, &(class, x0, x1))| scored(at as u32, at as u32 + 1, x0, x1, &[(class, GOOD)]))
        .collect();
    let path = (0..items.len()).collect();
    (items, path)
}

#[test]
fn a_letter_stands_on_the_grid_only_at_the_cell_pitch_of_the_ideographs_beside_it() {
    let ideographs = [(0, 40), (44, 84), (88, 128), (132, 172)];
    let grid = |letter: (i32, i32)| {
        let mut glyphs: Vec<(u32, i32, i32)> =
            ideographs.iter().map(|&(x0, x1)| (2, x0, x1)).collect();
        glyphs.push((WIDE_LETTER, letter.0, letter.1));
        glyphs.push((2, letter.0 + 44, letter.1 + 44));
        let (items, path) = path_of_classes(&glyphs);
        placed(&items, &path, &KINDS, HEIGHT)[4].kind
    };
    assert_eq!(grid((186, 206)), Kind::Ideographic);
    assert_eq!(grid((180, 200)), Kind::Latin);
}
