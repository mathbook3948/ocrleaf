use super::*;
use crate::bigram_file::BigramData;
use crate::bigram_file::serialize;
use crate::decode::spacing::PageSpacing;
use crate::decode::spacing::Placed;
use crate::decode::spacing::Spacing;
use crate::decode::spacing::Tail;
use crate::decode::spacing::WordGaps;
use crate::decode::spacing::digit_width;
use crate::decode::spacing::fallback_gap;
use crate::decode::spacing::holds_a_serial;
use crate::decode::spacing::letter_gap;
use crate::decode::spacing::placed;
use crate::decode::spacing::settle_grid;
use crate::decode::spacing::spacing_of;
use crate::decode::spacing::system_costs;
use crate::decode::spacing::text_height;
use crate::recognizer::Candidate;
use crate::recognizer::InkBox;
use crate::recognizer::SHORTLIST;

const UNIT: u32 = 256;
const HEIGHT: i32 = 32;
const NO_PAGE: [u32; crate::script::KINDS] = [0; crate::script::KINDS];

fn weights() -> Weights {
    Weights {
        params: DecodeParams {
            lambda: 48,
            reject: 3200,
            relief: 0,
            inner_gap: 0,
            wide: 0,
            space_gain: 4096,
            junk: 0,
            join: 0,
            script: 0,
            unseen: 0,
            model_join: 0,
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
        farther_dash: 0,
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
            style: crate::recognizer::Style::Merged,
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

#[test]
fn a_line_a_pixel_or_two_tall_still_has_a_word_gap_range() {
    let boxes = [(0, 3), (5, 8), (10, 13), (20, 23), (25, 28), (30, 33)];
    for height in [-3, 0, 1, 2, 3, 5] {
        let (items, path) = path_at(&boxes);
        let spacing = spacing_of(
            &items,
            &path,
            height,
            &[],
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default(),
        );
        assert!(spacing.word_gap.is_none_or(|gap| gap >= 2), "{height}");
    }
}

fn word_gap_of(items: &[Scored], path: &[usize]) -> Option<i32> {
    spacing_of(
        items,
        path,
        HEIGHT,
        &[],
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    )
    .word_gap
}

fn linker_with<'a>(
    bigrams: Option<&'a Bigrams<'a>>,
    word_gap: Option<i32>,
    space_gain: u32,
) -> Linker<'a> {
    Linker {
        bigrams,
        kinds: &[],
        reaches: &[],
        bearings: Bearings::default(),
        typical: None,
        systems: &[],
        spacing: Spacing::new(word_gap, 0, HEIGHT),
        space_gain,
        lambda: 48,
        script_weight: 0,
        unseen_weight: 0,
        relief: 0,
        apart: [(0, 0); crate::recognizer::APART_RUNS],
        rare: 0,
        dashes: [u32::MAX; 2],
        asterisk: u32::MAX,
        underscore: u32::MAX,
        numerals: [u32::MAX; DIGITS],
        digits: DigitWidths::default(),
        above: None,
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
fn a_space_is_not_charged_for_the_part_of_a_gap_that_the_reach_of_its_letters_hides() {
    let bytes = bigrams(&[(0, 1, 15), (0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let plain = Linker {
        kinds: &[Kind::AsciiLetter; 2],
        spacing: Spacing {
            letter_gap: 3,
            ..Spacing::new(Some(8), 0, HEIGHT)
        },
        ..linker(Some(&model), Some(8))
    };
    let reaching = Linker {
        reaches: &[0, 70, 0, 0],
        ..plain
    };
    assert!(!plain.link(0, 1, 6).1);
    assert!(reaching.link(0, 1, 6).1);
    assert_eq!(reaching.link(0, 1, 6).0, plain.link(0, 1, 8).0);
    assert!(!reaching.link(1, 0, 6).1);
    assert!(reaching.link(0, 1, 5).0 > reaching.link(0, 1, 6).0);
    assert!(reaching.link(0, 1, 5).0 < plain.link(0, 1, 6).0);
}

#[test]
fn the_reach_past_the_letter_gap_of_the_line_hides_half_as_much() {
    let bytes = bigrams(&[(0, 1, 15), (0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let with_letter_gap = |letter_gap| Linker {
        kinds: &[Kind::AsciiLetter; 2],
        reaches: &[0, 125, 0, 0],
        spacing: Spacing {
            letter_gap,
            ..Spacing::new(Some(8), 0, HEIGHT)
        },
        ..linker(Some(&model), Some(8))
    };
    let free = with_letter_gap(4).link(0, 1, 8).0;
    assert_eq!(with_letter_gap(4).link(0, 1, 4).0, free);
    assert_eq!(with_letter_gap(2).link(0, 1, 5).0, free);
    assert!(with_letter_gap(2).link(0, 1, 4).0 > free);
    assert_eq!(with_letter_gap(0).link(0, 1, 6).0, free);
    assert!(with_letter_gap(0).link(0, 1, 5).0 > free);
}

#[test]
fn the_reach_of_a_letter_gives_no_room_to_a_joined_reading_or_beside_a_syllable() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let plain = Linker {
        kinds: &[Kind::AsciiLetter; 2],
        ..linker(Some(&model), Some(8))
    };
    let reaching = Linker {
        reaches: &[90, 90, 90, 90],
        ..plain
    };
    for gap in [8, 9, 12, 40] {
        assert_eq!(reaching.link(0, 1, gap), plain.link(0, 1, gap));
    }
    let bytes = bigrams(&[(0, 1, 15), (0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let beside_a_syllable = Linker {
        kinds: &[Kind::AsciiLetter, Kind::Hangul],
        reaches: &[90, 90, 90, 90],
        ..linker(Some(&model), Some(8))
    };
    assert_eq!(
        beside_a_syllable.link(0, 1, 6),
        linker(Some(&model), Some(8)).link(0, 1, 6)
    );
}

const fn sides<const N: usize, const M: usize>(values: [i16; N]) -> [u8; M] {
    let mut bytes = [0u8; M];
    let mut at = 0;
    while at < N {
        let pair = values[at].to_le_bytes();
        bytes[2 * at] = pair[0];
        bytes[2 * at + 1] = pair[1];
        at += 1;
    }
    bytes
}

const HOOKED: &[u8] = &sides::<4, 8>([35, -90, 35, 35]);
const PLAIN: &[u8] = &sides::<4, 8>([35; 4]);

fn hooked<'a>(bigrams: Option<&'a Bigrams<'a>>, letter_gap: i32, bearings: &'a [u8]) -> Linker<'a> {
    Linker {
        kinds: &[Kind::AsciiLetter; 2],
        bearings: Bearings::over(bearings),
        typical: Some([35; 2]),
        spacing: Spacing {
            letter_gap,
            ..Spacing::new(Some(8), 0, HEIGHT)
        },
        ..linker(bigrams, Some(8))
    }
}

#[test]
fn a_join_pays_for_the_part_of_a_gap_that_a_short_bearing_hides() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let plain = hooked(Some(&model), 4, PLAIN);
    let short = hooked(Some(&model), 4, HOOKED);
    assert_eq!(short.link(0, 1, 3), plain.link(0, 1, 3));
    assert_eq!(short.link(0, 1, 4).0, plain.link(0, 1, 8).0);
    assert!(short.link(0, 1, 5).0 > plain.link(0, 1, 5).0);
    assert_eq!(short.link(0, 1, 5).0, plain.link(0, 1, 9).0);
    assert_eq!(short.link(1, 0, 9), plain.link(1, 0, 9));
}

#[test]
fn a_short_bearing_past_the_letter_gap_of_the_line_hides_half_as_much() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let free = hooked(Some(&model), 0, PLAIN).link(0, 1, 8).0;
    assert_eq!(hooked(Some(&model), 0, HOOKED).link(0, 1, 6).0, free);
    assert!(hooked(Some(&model), 0, HOOKED).link(0, 1, 7).0 > free);
    assert_eq!(hooked(Some(&model), 2, HOOKED).link(0, 1, 5).0, free);
    assert!(hooked(Some(&model), 2, HOOKED).link(0, 1, 6).0 > free);
}

#[test]
fn without_a_language_model_the_gap_that_a_short_bearing_hides_counts_toward_a_space() {
    let plain = hooked(None, 4, PLAIN);
    let short = hooked(None, 4, HOOKED);
    assert_eq!(plain.link(0, 1, 7), (0, false));
    assert_eq!(short.link(0, 1, 3), (0, false));
    assert_eq!(short.link(0, 1, 4), (0, true));
    assert_eq!(short.link(1, 0, 7), (0, false));
}

#[test]
fn a_short_bearing_hides_nothing_when_the_templates_show_no_typical_bearing() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let unknown = |bigrams, bearings| Linker {
        typical: None,
        systems: &[],
        ..hooked(bigrams, 4, bearings)
    };
    for gap in [4, 7, 8, 9] {
        assert_eq!(
            unknown(Some(&model), HOOKED).link(0, 1, gap),
            unknown(Some(&model), PLAIN).link(0, 1, gap)
        );
        assert_eq!(
            unknown(None, HOOKED).link(0, 1, gap),
            unknown(None, PLAIN).link(0, 1, gap)
        );
    }
}

#[test]
fn a_short_bearing_hides_nothing_beside_a_syllable_or_on_a_line_with_a_pitch() {
    let bytes = bigrams(&[(0, 1, 2), (0, 4, 15), (4, 1, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let beside = |bearings| Linker {
        kinds: &[Kind::AsciiLetter, Kind::Hangul],
        ..hooked(Some(&model), 4, bearings)
    };
    assert_eq!(beside(HOOKED).link(0, 1, 9), beside(PLAIN).link(0, 1, 9));
    let pitched = |bearings| Linker {
        spacing: Spacing::new(Some(8), 30, HEIGHT),
        ..hooked(Some(&model), 4, bearings)
    };
    assert_eq!(pitched(HOOKED).link(0, 1, 9), pitched(PLAIN).link(0, 1, 9));
}

#[test]
fn the_reach_of_a_letter_gives_no_room_on_a_line_with_a_pitch() {
    let bytes = bigrams(&[(0, 1, 15), (0, 4, 1), (4, 1, 1)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let on = |pitch: i32, reaches: &'static [u8]| Linker {
        kinds: &[Kind::AsciiLetter; 2],
        reaches,
        spacing: Spacing::new(Some(8), pitch, HEIGHT),
        ..linker(Some(&model), Some(8))
    };
    assert_ne!(on(0, &[90; 4]).link(0, 1, 6), on(0, &[]).link(0, 1, 6));
    assert_eq!(on(30, &[90; 4]).link(0, 1, 6), on(30, &[]).link(0, 1, 6));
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
fn the_relief_is_a_share_of_the_middle_distance_of_the_first_reading() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, 40)]),
        scored(1, 2, 12, 22, &[(1, 60), (2, 10)]),
        scored(2, 3, 24, 34, &[(2, 900)]),
        scored(0, 3, 0, 34, &[(3, 1)]),
    ];
    let mut weights = weights();
    assert_eq!(relief_of(&weights, &items, &[0, 1, 2]), 0);
    weights.params.relief = 50;
    assert_eq!(relief_of(&weights, &items, &[0, 1, 2]), 60 * 16 / 2);
    assert_eq!(relief_of(&weights, &items, &[]), 0);
}

#[test]
fn what_the_model_charges_each_character_does_not_join_two_letters_into_one_glyph() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, 60)]),
        scored(1, 2, 12, 22, &[(0, 60)]),
        scored(0, 2, 0, 22, &[(2, 130)]),
    ];
    let bytes = bigrams(&[]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let classes = |weights: &Weights, linker: &Linker| -> Vec<u32> {
        let reading = beam(weights, linker, &items, 2);
        reading.chars.iter().map(|&(class, _)| class).collect()
    };
    let mut weights = weights();
    assert_eq!(classes(&weights, &linker(None, None)), vec![0, 0]);
    assert_eq!(classes(&weights, &linker(Some(&model), None)), vec![2]);
    weights.params.relief = 50;
    let relieved = Linker {
        relief: relief_of(&weights, &items, &[0, 1]),
        above: None,
        ..linker(Some(&model), None)
    };
    assert_eq!(classes(&weights, &relieved), vec![0, 0]);
}

#[test]
fn a_piece_that_sits_on_a_class_gets_back_no_more_than_its_distance() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, 10)]),
        scored(1, 2, 12, 22, &[(0, 10)]),
        scored(0, 2, 0, 22, &[(2, 150)]),
    ];
    let bytes = bigrams(&[]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let mut weights = weights();
    weights.params.junk = 16_000;
    let relieved = Linker {
        relief: 3000,
        above: None,
        ..linker(Some(&model), None)
    };
    let (reading, cost) = beam_with_cost(&weights, &relieved, &items, 2);
    let classes: Vec<u32> = reading.chars.iter().map(|&(class, _)| class).collect();
    assert_eq!(classes, vec![2]);
    let plain = Linker {
        relief: 2400,
        above: None,
        ..linker(Some(&model), None)
    };
    assert_eq!(beam_with_cost(&weights, &plain, &items, 2).1, cost);
}

#[test]
fn a_reading_with_the_model_pays_its_own_cost_for_an_edge_over_two_pieces() {
    let items = vec![
        scored(0, 1, 0, 10, &[(0, 100)]),
        scored(1, 2, 12, 22, &[(0, 100)]),
        scored(0, 2, 0, 22, &[(2, 130)]),
    ];
    let bytes = bigrams(&[]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let classes = |weights: &Weights, linker: &Linker| -> Vec<u32> {
        let reading = beam(weights, linker, &items, 2);
        reading.chars.iter().map(|&(class, _)| class).collect()
    };
    let mut weights = weights();
    weights.params.join = 2000;
    assert_eq!(classes(&weights, &linker(None, None)), vec![0, 0]);
    assert_eq!(classes(&weights, &linker(Some(&model), None)), vec![2]);
    weights.params.model_join = 2000;
    assert_eq!(classes(&weights, &linker(Some(&model), None)), vec![0, 0]);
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
        scored_at: Vec::new(),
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
        reaches: &[],
        bearings: Bearings::default(),
        typical: None,
        systems: &[],
        spacing,
        space_gain: 4096,
        lambda: 48,
        script_weight: 0,
        unseen_weight: 0,
        relief: 0,
        apart: [(0, 0); crate::recognizer::APART_RUNS],
        rare: 0,
        dashes: [u32::MAX; 2],
        asterisk: u32::MAX,
        underscore: u32::MAX,
        numerals: [u32::MAX; DIGITS],
        digits: DigitWidths::default(),
        above: None,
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
    let spacing = spacing_of(
        &items,
        &path,
        40,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert!((30..=36).contains(&spacing.pitch), "{}", spacing.pitch);
    let linker = kinded(spacing);
    let tail = |at: usize| Tail {
        class: 0,
        x0: boxes[at].0,
        x1: boxes[at].1,
        pitched: false,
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
fn a_syllable_is_measured_from_the_edge_of_its_cell_to_a_character_of_another_kind() {
    const SYLLABLE: u32 = 0;
    const MARK: u32 = 5;
    let pitched = kinded(Spacing::new(Some(7), 34, 40));
    let tail = |class: u32, x0: i32, x1: i32| Tail {
        class,
        x0,
        x1,
        pitched: false,
    };
    assert_eq!(pitched.gap(tail(SYLLABLE, 0, 26), MARK, 34, 39), 4);
    assert_eq!(pitched.gap(tail(SYLLABLE, 0, 34), MARK, 42, 47), 8);
    assert_eq!(pitched.gap(tail(MARK, 0, 5), SYLLABLE, 13, 39), 4);
    assert_eq!(pitched.gap(tail(SYLLABLE, 0, 40), MARK, 42, 47), 2);
    assert_eq!(pitched.gap(tail(SYLLABLE, 0, 26), MARK, 28, 33), 0);
    let unpitched = kinded(Spacing::new(Some(7), 0, 40));
    assert_eq!(unpitched.gap(tail(SYLLABLE, 0, 26), MARK, 34, 39), 8);
}

#[test]
fn a_character_on_a_pitched_line_gives_up_the_mean_bearing_of_its_class() {
    const SYLLABLE: u32 = 0;
    const LATIN: u32 = 4;
    const LETTER: u32 = 8;
    const DIGIT: u32 = 9;
    let mut milli = [0i16; 20];
    milli[8..10].copy_from_slice(&[-25, 0]);
    milli[16..18].copy_from_slice(&[50, 50]);
    milli[18..20].copy_from_slice(&[75, 75]);
    let bearings = sides::<20, 40>(milli);
    let tail = |class: u32, x0: i32, x1: i32, pitched: bool| Tail {
        class,
        x0,
        x1,
        pitched,
    };
    let pitched = Linker {
        bearings: Bearings::over(&bearings),
        ..kinded(Spacing::new(Some(7), 34, 40))
    };
    assert_eq!(pitched.gap(tail(SYLLABLE, 0, 26, false), LETTER, 36, 50), 4);
    assert_eq!(pitched.gap(tail(LETTER, 0, 14, false), LETTER, 20, 34), 2);
    assert_eq!(pitched.gap(tail(LETTER, 0, 14, false), LATIN, 20, 34), 5);
    assert_eq!(pitched.gap(tail(DIGIT, 0, 10, false), LETTER, 16, 30), 1);
    assert_eq!(pitched.gap(tail(DIGIT, 0, 10, false), DIGIT, 16, 26), 0);
    assert_eq!(pitched.gap(tail(DIGIT, 0, 10, false), DIGIT, 30, 40), 14);
    let mut stepping = Spacing::new(Some(7), 34, 40);
    stepping.digit_pitch = 12;
    let stepping = Linker {
        bearings: Bearings::over(&bearings),
        ..kinded(stepping)
    };
    assert_eq!(stepping.gap(tail(DIGIT, 0, 10, false), DIGIT, 30, 40), 20);
    let mut narrow_one = Spacing::new(Some(7), 34, 40);
    narrow_one.digit_width = 16;
    let narrow_one = Linker {
        bearings: Bearings::over(&bearings),
        ..kinded(narrow_one)
    };
    assert_eq!(narrow_one.gap(tail(DIGIT, 0, 6, false), DIGIT, 20, 36), 6);
    assert_eq!(narrow_one.gap(tail(DIGIT, 0, 6, false), DIGIT, 34, 50), 20);
    assert_eq!(narrow_one.gap(tail(DIGIT, 0, 16, false), DIGIT, 30, 46), 8);
    assert_eq!(narrow_one.gap(tail(DIGIT, 0, 6, false), LETTER, 16, 30), 5);
    assert_eq!(pitched.gap(tail(LETTER, 0, 14, true), LETTER, 20, 34), 4);
    assert_eq!(pitched.gap(tail(LETTER, 0, 14, false), LETTER, 16, 30), 0);
    let unpitched = Linker {
        bearings: Bearings::over(&bearings),
        ..kinded(Spacing::new(Some(7), 0, 40))
    };
    assert_eq!(unpitched.gap(tail(LETTER, 0, 14, false), LETTER, 20, 34), 6);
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
        spacing_of(
            &items,
            &path,
            HEIGHT,
            &KINDS,
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default()
        )
        .word_gap,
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
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Latin.index()]);
    let mut linker = kinded(spacing);
    linker.script_weight = 16;
    assert!(linker.script_cost(0) < linker.script_cost(4));
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22)]);
    assert_eq!(
        spacing_of(
            &items,
            &path,
            HEIGHT,
            &KINDS,
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default()
        )
        .script,
        [0; crate::script::KINDS]
    );
}

#[test]
fn a_page_prior_gives_a_short_line_the_script_of_its_page() {
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22)]);
    let page = [0, 0, 40, 0];
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        page,
        PageSpacing::default(),
    );
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Hangul.index()]);
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Ideographic.index()]);
}

#[test]
fn a_long_line_outweighs_a_small_page_prior() {
    let (items, path) = path_of_class(0, &[(0, 10), (12, 22), (24, 34), (36, 46), (48, 58)]);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0, 0, 2, 0],
        PageSpacing::default(),
    );
    assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Latin.index()]);
}

#[test]
fn digits_and_marks_take_no_side_in_the_script_of_a_line() {
    let (items, path) = path_of_class(5, &[(0, 10), (12, 22), (24, 34), (36, 46)]);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [8, 0, 0, 0],
        PageSpacing::default(),
    );
    assert_eq!(spacing.script[Kind::Neutral.index()], 0);
    let (items, path) = path_of_class(4, &[(0, 10), (12, 22), (24, 34), (36, 46)]);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [8, 0, 0, 0],
        PageSpacing::default(),
    );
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
const ASCII_LETTER: u32 = 8;
const ASCII_DIGIT: u32 = 9;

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

const NARROW_BOXES: [(i32, i32); 6] = [
    (10, 22),
    (42, 54),
    (74, 86),
    (106, 118),
    (138, 150),
    (170, 182),
];

fn twin_of(class: u32) -> Option<u32> {
    match class {
        ASCII_LETTER => Some(WIDE_LETTER),
        WIDE_LETTER => Some(ASCII_LETTER),
        ASCII_DIGIT => Some(WIDE_DIGIT),
        WIDE_DIGIT => Some(ASCII_DIGIT),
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
        scored_at: Vec::new(),
    }
}

const IDEOGRAPH: u32 = 2;

fn after_an_ideograph(classes: &[u32], boxes: &[(i32, i32)]) -> (Vec<u32>, Vec<(i32, i32)>) {
    let mut all_classes = vec![IDEOGRAPH];
    all_classes.extend_from_slice(classes);
    let mut all_boxes = vec![(-28, -4)];
    all_boxes.extend_from_slice(boxes);
    (all_classes, all_boxes)
}

fn path_of_classes(classes: &[u32], boxes: &[(i32, i32)]) -> (Vec<Scored>, Vec<usize>) {
    let items: Vec<Scored> = classes
        .iter()
        .zip(boxes)
        .enumerate()
        .map(|(at, (&class, &(x0, x1)))| scored(at as u32, at as u32 + 1, x0, x1, &[(class, GOOD)]))
        .collect();
    let path = (0..items.len()).collect();
    (items, path)
}

fn reading_after_an_ideograph(classes: &[u32], boxes: &[(i32, i32)]) -> Reading {
    let (classes, boxes) = after_an_ideograph(classes, boxes);
    reading_of(&classes, &boxes)
}

fn classes_of(reading: &Reading) -> Vec<u32> {
    reading.chars.iter().map(|&(class, _)| class).collect()
}

fn script_of(class: u32, boxes: &[(i32, i32)], prior: [u32; crate::script::KINDS]) -> Spacing {
    let (items, path) = path_of_class(class, boxes);
    spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        prior,
        PageSpacing::default(),
    )
}

#[test]
fn full_width_letters_off_the_grid_are_latin_letters_with_spaces_between_words() {
    let spacing = script_of(WIDE_LETTER, &LATIN_BOXES, [0; crate::script::KINDS]);
    assert!(spacing.word_gap.is_some());
    assert!(spacing.script[Kind::Latin.index()] < spacing.script[Kind::Ideographic.index()]);
}

#[test]
fn letters_of_either_form_on_the_grid_make_no_word_gap() {
    for class in [WIDE_LETTER, ASCII_LETTER, WIDE_DIGIT, ASCII_DIGIT] {
        let (classes, boxes) = after_an_ideograph(&[class; 6], &GRID_BOXES);
        let (items, path) = path_of_classes(&classes, &boxes);
        let spacing = spacing_of(
            &items,
            &path,
            HEIGHT,
            &KINDS,
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default(),
        );
        assert_eq!(spacing.word_gap, None, "class {class}");
    }
}

#[test]
fn letters_of_either_form_off_the_grid_have_spaces_between_words() {
    for class in [WIDE_LETTER, ASCII_LETTER] {
        let spacing = script_of(class, &LATIN_BOXES, [0; crate::script::KINDS]);
        assert!(spacing.word_gap.is_some(), "class {class}");
    }
}

#[test]
fn letters_on_the_grid_still_count_as_letters_in_the_script_of_the_line() {
    for class in [WIDE_LETTER, ASCII_LETTER] {
        let spacing = script_of(class, &GRID_BOXES, [0; crate::script::KINDS]);
        assert!(
            spacing.script[Kind::Latin.index()] < spacing.script[Kind::Ideographic.index()],
            "class {class}"
        );
    }
}

#[test]
fn digits_of_either_form_take_no_side_in_the_script_of_a_line() {
    for (class, boxes) in [
        (WIDE_DIGIT, &LATIN_BOXES[..]),
        (WIDE_DIGIT, &GRID_BOXES[..]),
        (ASCII_DIGIT, &GRID_BOXES[..]),
    ] {
        let spacing = script_of(class, boxes, [8, 0, 0, 0]);
        assert!(spacing.script[Kind::Hangul.index()] < spacing.script[Kind::Ideographic.index()]);
        assert_eq!(
            spacing.script[Kind::Latin.index()],
            spacing.script[Kind::Ideographic.index()]
        );
    }
}

#[test]
fn a_run_with_one_irregular_step_is_on_the_grid_in_none_of_its_glyphs() {
    let (items, path) = path_of_class(WIDE_LETTER, &[(0, 24), (32, 56), (62, 76), (78, 92)]);
    let found = placed(&items, &path, &KINDS, HEIGHT);
    assert!(found.iter().all(|glyph| !glyph.grid));
}

#[test]
fn ascii_letters_on_the_grid_are_found_on_it_and_keep_their_kind() {
    let (classes, boxes) = after_an_ideograph(&[ASCII_LETTER; 6], &GRID_BOXES);
    let (items, path) = path_of_classes(&classes, &boxes);
    let found = placed(&items, &path, &KINDS, HEIGHT);
    assert!(found[1..].iter().all(|glyph| glyph.grid));
    assert!(
        found[1..]
            .iter()
            .all(|glyph| glyph.kind == Kind::AsciiLetter)
    );
}

#[test]
fn a_full_width_mark_in_a_line_without_an_ideographic_character_becomes_its_ascii_mark() {
    let kinds = [
        Kind::Hangul,
        Kind::Ideographic,
        Kind::WideMark,
        Kind::Neutral,
    ];
    let twin = |class: u32| (class == 2).then_some(3);
    let mut korean = reading_of(&[0, 2, 0], &GRID_BOXES[..3]);
    settle_grid(&mut korean, HEIGHT, &kinds, NO_PAGE, &twin);
    assert_eq!(classes_of(&korean), vec![0, 3, 0]);
    let mut japanese = reading_of(&[1, 2, 0], &GRID_BOXES[..3]);
    settle_grid(&mut japanese, HEIGHT, &kinds, NO_PAGE, &twin);
    assert_eq!(classes_of(&japanese), vec![1, 2, 0]);
    let mut cell = reading_of(&[2], &GRID_BOXES[..1]);
    settle_grid(&mut cell, HEIGHT, &kinds, [1, 6, 1, 0], &twin);
    assert_eq!(classes_of(&cell), vec![2]);
    let mut cell = reading_of(&[2], &GRID_BOXES[..1]);
    settle_grid(&mut cell, HEIGHT, &kinds, [6, 2, 0, 0], &twin);
    assert_eq!(classes_of(&cell), vec![3]);
    let mut ascii = reading_of(&[0, 3, 1], &GRID_BOXES[..3]);
    settle_grid(&mut ascii, HEIGHT, &kinds, NO_PAGE, &twin);
    assert_eq!(classes_of(&ascii), vec![0, 3, 1]);
}

#[test]
fn a_lone_ascii_digit_beside_ideographs_stays_ascii() {
    let mut reading = reading_of(&[2, ASCII_DIGIT, 3], &[(4, 28), (36, 60), (68, 92)]);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(classes_of(&reading), vec![2, ASCII_DIGIT, 3]);
}

#[test]
fn ascii_letters_and_digits_on_the_grid_become_their_full_width_forms() {
    let mut reading = reading_of(
        &[2, ASCII_DIGIT, ASCII_DIGIT, 3, ASCII_LETTER, ASCII_LETTER],
        &GRID_BOXES,
    );
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(
        classes_of(&reading),
        vec![2, WIDE_DIGIT, WIDE_DIGIT, 3, WIDE_LETTER, WIDE_LETTER]
    );
}

#[test]
fn a_run_of_both_forms_on_the_grid_is_put_into_the_full_width_form_whole() {
    let mut reading = reading_after_an_ideograph(
        &[
            ASCII_LETTER,
            WIDE_LETTER,
            ASCII_LETTER,
            ASCII_DIGIT,
            WIDE_DIGIT,
        ],
        &GRID_BOXES[..5],
    );
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(
        classes_of(&reading),
        vec![
            IDEOGRAPH,
            WIDE_LETTER,
            WIDE_LETTER,
            WIDE_LETTER,
            WIDE_DIGIT,
            WIDE_DIGIT
        ]
    );
}

#[test]
fn a_run_of_both_forms_off_the_grid_is_put_into_the_ascii_form_whole() {
    let mut reading = reading_of(
        &[ASCII_LETTER, WIDE_LETTER, ASCII_LETTER, WIDE_DIGIT],
        &LATIN_BOXES[..4],
    );
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(
        classes_of(&reading),
        vec![ASCII_LETTER, ASCII_LETTER, ASCII_LETTER, ASCII_DIGIT]
    );
}

#[test]
fn a_run_with_a_regular_end_and_an_irregular_start_is_not_converted_in_part() {
    let boxes = [
        (0, 14),
        (20, 34),
        (46, 70),
        (78, 102),
        (110, 134),
        (142, 166),
    ];
    let mut reading = reading_of(&[ASCII_LETTER; 6], &boxes);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(classes_of(&reading), vec![ASCII_LETTER; 6]);
}

#[test]
fn letters_whose_ink_does_not_fill_their_cells_stay_ascii_on_the_same_pitch() {
    let mut reading = reading_after_an_ideograph(&[ASCII_LETTER; 6], &NARROW_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(classes_of(&reading)[1..], [ASCII_LETTER; 6]);
    let mut reading = reading_after_an_ideograph(&[ASCII_LETTER; 6], &GRID_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(classes_of(&reading)[1..], [WIDE_LETTER; 6]);
}

#[test]
fn letters_on_a_one_em_pitch_with_no_ideograph_on_the_line_stay_ascii() {
    let mut reading = reading_of(&[ASCII_LETTER, ASCII_DIGIT, ASCII_DIGIT], &GRID_BOXES[..3]);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(
        classes_of(&reading),
        vec![ASCII_LETTER, ASCII_DIGIT, ASCII_DIGIT]
    );
}

#[test]
fn ascii_letters_in_a_latin_line_stay_ascii() {
    let classes = [ASCII_LETTER; 12];
    let mut reading = reading_of(&classes, &LATIN_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    assert_eq!(classes_of(&reading), classes.to_vec());
}

#[test]
fn a_form_with_no_twin_stays_as_it_is() {
    let mut reading = reading_after_an_ideograph(&[ASCII_LETTER; 6], &GRID_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &|_| None);
    assert_eq!(classes_of(&reading)[1..], [ASCII_LETTER; 6]);
}

#[test]
fn a_settled_run_is_not_spaced_across_its_grid() {
    let mut reading = reading_after_an_ideograph(&[ASCII_LETTER; 6], &GRID_BOXES);
    settle_grid(&mut reading, HEIGHT, &KINDS, NO_PAGE, &twin_of);
    let linker = kinded(Spacing::new(Some(4), 0, HEIGHT));
    let text = text_of(&reading, &linker, &|class| char::from(b'a' + class as u8));
    assert_eq!(text, "cgggggg");
}

#[test]
fn a_letter_run_on_the_grid_does_not_lose_its_last_letter_to_a_digit_of_its_shape() {
    let boxes = [
        (4, 28),
        (36, 60),
        (68, 92),
        (100, 124),
        (132, 156),
        (164, 188),
        (196, 220),
        (228, 252),
    ];
    let classes = [
        2,
        2,
        2,
        WIDE_LETTER,
        WIDE_LETTER,
        WIDE_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
    ];
    let items: Vec<Scored> = classes
        .iter()
        .zip(boxes)
        .enumerate()
        .map(|(at, (&class, (x0, x1)))| {
            let candidates: &[(u32, u32)] = if at == 7 {
                &[(ASCII_LETTER, GOOD), (ASCII_DIGIT, GOOD + 1)]
            } else {
                &[(class, GOOD)]
            };
            scored(at as u32, at as u32 + 1, x0, x1, candidates)
        })
        .collect();
    let path: Vec<usize> = (0..items.len()).collect();
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    let mut linker = kinded(spacing);
    linker.script_weight = 16;
    let reading = beam(&weights(), &linker, &items, items.len());
    assert_eq!(
        reading.chars.last().map(|&(class, _)| class),
        Some(ASCII_LETTER)
    );
}

#[test]
fn a_line_whose_gaps_are_all_as_wide_as_a_space_is_spaced_at_every_gap() {
    let boxes: Vec<(i32, i32)> = (0..6).map(|at| (at * 24, at * 24 + 12)).collect();
    let (items, path) = path_of_class(4, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert_eq!(spacing.word_gap, Some(fallback_gap(HEIGHT)));
}

#[test]
fn a_line_whose_gaps_are_all_as_narrow_as_those_between_letters_is_not_spaced() {
    let boxes: Vec<(i32, i32)> = (0..6).map(|at| (at * 16, at * 16 + 13)).collect();
    let (items, path) = path_of_class(4, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert_eq!(spacing.word_gap, None);
}

const MARK: u32 = 5;

fn glyph(at: u32, class: u32, x0: i32, x1: i32, y0: i32) -> Scored {
    let mut item = scored(at, at + 1, x0, x1, &[(class, GOOD)]);
    item.edge.y0 = y0;
    item
}

fn number_line(mark_top: i32) -> (Vec<Scored>, Vec<usize>) {
    let glyphs = [
        (LATIN, 0, 10, 0),
        (LATIN, 14, 24, 0),
        (ASCII_DIGIT, 44, 54, 0),
        (ASCII_DIGIT, 58, 68, 0),
        (MARK, 76, 80, mark_top),
        (ASCII_DIGIT, 90, 100, 0),
        (ASCII_DIGIT, 104, 114, 0),
        (ASCII_DIGIT, 118, 128, 0),
        (LATIN, 148, 158, 0),
        (LATIN, 162, 172, 0),
    ];
    let items: Vec<Scored> = glyphs
        .iter()
        .enumerate()
        .map(|(at, &(class, x0, x1, y0))| glyph(at as u32, class, x0, x1, y0))
        .collect();
    let path = (0..items.len()).collect();
    (items, path)
}

const LATIN: u32 = 4;

#[test]
fn a_mark_that_joins_two_digits_gives_no_evidence_for_the_word_gap() {
    let (items, path) = number_line(20);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert_eq!(spacing.word_gap, Some(12));
}

#[test]
fn a_glyph_as_tall_as_the_digits_between_them_is_evidence_like_any_other() {
    let (items, path) = number_line(0);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert!(spacing.word_gap.is_some_and(|gap| gap < 12), "{spacing:?}");
}

fn word_then_digits(steps: &[i32], first: i32) -> (Linker<'static>, Vec<(i32, i32)>) {
    let mut boxes: Vec<(i32, i32)> = (0..4).map(|at| (at * 15, at * 15 + 12)).collect();
    let mut classes = vec![ASCII_LETTER; 4];
    let mut x0 = boxes[3].1 + first;
    for &step in steps {
        boxes.push((x0, x0 + 12));
        classes.push(ASCII_DIGIT);
        x0 += step;
    }
    boxes.push((x0, x0 + 12));
    classes.push(ASCII_DIGIT);
    let (items, path) = path_of_classes(&classes, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    (kinded(spacing), boxes)
}

fn spaced_between(linker: &Linker, boxes: &[(i32, i32)], at: usize) -> bool {
    let before = Tail {
        class: ASCII_DIGIT,
        x0: boxes[at - 1].0,
        x1: boxes[at - 1].1,
        pitched: false,
    };
    let gap = linker.gap(before, ASCII_DIGIT, boxes[at].0, boxes[at].1);
    linker.link(ASCII_DIGIT, ASCII_DIGIT, gap).1
}

#[test]
fn digits_set_apart_by_a_word_gap_of_their_line_are_spaced_though_it_is_under_half_their_height() {
    let (linker, boxes) = word_then_digits(&[25, 25, 25, 25], 13);
    assert_eq!(linker.spacing.digit_pitch, 0);
    for at in 5..9 {
        assert!(spaced_between(&linker, &boxes, at), "{at}");
    }
}

#[test]
fn a_digit_pair_set_at_the_pitch_of_a_number_is_not_spaced_beside_a_pair_that_breaks_it() {
    let (linker, boxes) = word_then_digits(&[25, 20], 13);
    assert_eq!(linker.spacing.digit_pitch, 20);
    assert!(spaced_between(&linker, &boxes, 5), "{:?}", linker.spacing);
    assert!(!spaced_between(&linker, &boxes, 6));
}

#[test]
fn a_narrow_digit_at_the_pitch_of_the_numbers_of_its_line_is_not_spaced() {
    let mut boxes: Vec<(i32, i32)> = (0..4).map(|at| (at * 15, at * 15 + 12)).collect();
    let mut classes = vec![ASCII_LETTER; 4];
    for at in 0..4 {
        boxes.push((70 + at * 20, 82 + at * 20));
        classes.push(ASCII_DIGIT);
    }
    for at in 0..2 {
        boxes.push((170 + at * 15, 182 + at * 15));
        classes.push(ASCII_LETTER);
    }
    boxes.push((219, 223));
    boxes.push((231, 243));
    classes.extend([ASCII_DIGIT, ASCII_DIGIT]);
    let (items, path) = path_of_classes(&classes, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    let linker = kinded(spacing);
    assert_eq!(linker.spacing.digit_pitch, 20, "{:?}", linker.spacing);
    for at in [5, 6, 7, 11] {
        assert!(!spaced_between(&linker, &boxes, at), "{at}");
    }
}

#[test]
fn narrow_digits_beside_one_that_fills_the_pitch_are_not_spaced() {
    let mut boxes: Vec<(i32, i32)> = (0..4).map(|at| (at * 15, at * 15 + 12)).collect();
    boxes.extend([(80, 92), (95, 107), (137, 139), (157, 159), (172, 184)]);
    let mut classes = vec![ASCII_LETTER; 6];
    classes.extend([ASCII_DIGIT; 3]);
    let (items, path) = path_of_classes(&classes, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    let linker = kinded(spacing);
    assert_eq!(linker.spacing.digit_pitch, 20, "{:?}", linker.spacing);
    for at in [7, 8] {
        assert!(!spaced_between(&linker, &boxes, at), "{at}");
    }
}

#[test]
fn a_digit_wider_than_the_pitch_does_not_join_spaced_digits() {
    let mut boxes: Vec<(i32, i32)> = (0..4).map(|at| (at * 15, at * 15 + 12)).collect();
    boxes.extend([(80, 92), (95, 107), (137, 139), (167, 169), (180, 216)]);
    let mut classes = vec![ASCII_LETTER; 6];
    classes.extend([ASCII_DIGIT; 3]);
    let (items, path) = path_of_classes(&classes, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    assert_eq!(spacing.digit_pitch, 0, "{spacing:?}");
}

#[test]
fn digits_alone_on_a_line_with_one_pitch_are_not_spaced() {
    let spaced: Vec<(i32, i32)> = (0..5).map(|at| (at * 32, at * 32 + 12)).collect();
    let close: Vec<(i32, i32)> = (0..5).map(|at| (at * 22, at * 22 + 12)).collect();
    let single: Vec<(i32, i32)> = vec![(0, 5), (14, 19)];
    for boxes in [spaced, close, single] {
        let (items, path) = path_of_class(ASCII_DIGIT, &boxes);
        let spacing = spacing_of(
            &items,
            &path,
            HEIGHT,
            &KINDS,
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default(),
        );
        assert_eq!(spacing.word_gap, None);
    }
}

#[test]
fn a_digit_pair_is_not_spaced_across_a_gap_far_under_the_word_gaps_of_its_line() {
    let boxes = [
        (0, 12),
        (15, 27),
        (30, 42),
        (45, 57),
        (79, 85),
        (94, 100),
        (122, 134),
        (137, 149),
        (171, 183),
    ];
    let classes = [
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_DIGIT,
        ASCII_DIGIT,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
    ];
    let (items, path) = path_of_classes(&classes, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    let linker = kinded(spacing);
    assert_eq!(linker.spacing.digit_pitch, 15);
    assert!(linker.spacing.digit_gap > 9, "{:?}", linker.spacing);
    assert!(linker.link(ASCII_LETTER, ASCII_LETTER, 22).1);
    let before = Tail {
        class: ASCII_DIGIT,
        x0: 79,
        x1: 85,
        pitched: false,
    };
    let gap = linker.gap(before, ASCII_DIGIT, 94, 100);
    assert!(!linker.link(ASCII_DIGIT, ASCII_DIGIT, gap).1);
    let apart = linker.gap(before, ASCII_DIGIT, 101, 107);
    assert!(linker.link(ASCII_DIGIT, ASCII_DIGIT, apart).1);
}

const PAGE_GAP: i32 = 300;

fn digits_beside_a_page(boxes: &[(i32, i32)], page_gap: i32) -> Spacing {
    let (items, path) = path_of_class(ASCII_DIGIT, boxes);
    spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing {
            word_gap: page_gap,
            ..PageSpacing::default()
        },
    )
}

fn digits_spaced_between(spacing: Spacing, boxes: &[(i32, i32)], at: usize) -> bool {
    spaced_between(&kinded(spacing), boxes, at)
}

#[test]
fn digits_alone_on_a_line_are_judged_by_the_word_gap_of_the_page() {
    let apart: Vec<(i32, i32)> = (0..5).map(|at| (at * 32, at * 32 + 12)).collect();
    let spacing = digits_beside_a_page(&apart, PAGE_GAP);
    assert!(spacing.word_gap.is_some(), "{spacing:?}");
    assert!(!spacing.undecided);
    for at in 1..5 {
        assert!(digits_spaced_between(spacing, &apart, at), "{at}");
    }
}

#[test]
fn digits_alone_on_a_line_at_the_pitch_of_a_number_are_not_spaced_beside_a_page() {
    let close: Vec<(i32, i32)> = (0..5).map(|at| (at * 15, at * 15 + 12)).collect();
    let spacing = digits_beside_a_page(&close, PAGE_GAP);
    for at in 1..5 {
        assert!(!digits_spaced_between(spacing, &close, at), "{at}");
    }
}

#[test]
fn two_digits_alone_on_a_line_are_not_spaced_beside_a_page() {
    let pair = [(0, 5), (14, 19)];
    let spacing = digits_beside_a_page(&pair, PAGE_GAP);
    assert_eq!(spacing.word_gap, None);
    assert!(!spacing.undecided);
}

#[test]
fn digits_alone_wait_for_a_page_that_has_shown_no_word_gap() {
    let apart: Vec<(i32, i32)> = (0..5).map(|at| (at * 32, at * 32 + 12)).collect();
    let spacing = digits_beside_a_page(&apart, 0);
    assert_eq!(spacing.word_gap, None);
    assert!(spacing.undecided);
}

const EVEN_GAPS: [i32; 6] = [5, 7, 9, 11, 13, 15];

fn a_line_of_gaps_in_one_group(classes: &[u32], page_gap: i32) -> Spacing {
    let mut left = 0;
    let boxes: Vec<(i32, i32)> = std::iter::once(0)
        .chain(EVEN_GAPS)
        .map(|gap| {
            left += gap;
            let ink = (left, left + 14);
            left += 14;
            ink
        })
        .collect();
    let (items, path) = path_of_classes(classes, &boxes);
    spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing {
            word_gap: page_gap,
            ..PageSpacing::default()
        },
    )
}

#[test]
fn a_line_whose_gaps_do_not_fall_into_two_groups_takes_the_word_gap_of_its_page() {
    let mut mixed = [ASCII_LETTER; 7];
    mixed[3] = ASCII_DIGIT;
    mixed[4] = ASCII_DIGIT;
    assert_eq!(a_line_of_gaps_in_one_group(&mixed, 0).word_gap, None);
    let beside = a_line_of_gaps_in_one_group(&mixed, PAGE_GAP);
    let shown = PAGE_GAP * HEIGHT / 1000;
    assert!(
        beside.word_gap.is_some_and(|gap| gap > 0 && gap <= shown),
        "{beside:?}"
    );
}

#[test]
fn a_line_mostly_of_characters_set_in_cells_does_not_take_the_word_gap_of_its_page() {
    let mut mixed = [IDEOGRAPH; 7];
    mixed[4] = ASCII_LETTER;
    mixed[5] = ASCII_DIGIT;
    mixed[6] = ASCII_DIGIT;
    let alone = a_line_of_gaps_in_one_group(&mixed, 0);
    let beside = a_line_of_gaps_in_one_group(&mixed, PAGE_GAP);
    assert_eq!(beside.word_gap, alone.word_gap);
    mixed[0] = ASCII_LETTER;
    mixed[1] = ASCII_LETTER;
    let alone = a_line_of_gaps_in_one_group(&mixed, 0);
    let beside = a_line_of_gaps_in_one_group(&mixed, PAGE_GAP);
    assert_ne!(beside.word_gap, alone.word_gap);
}

#[test]
fn a_line_without_two_digits_side_by_side_does_not_take_the_word_gap_of_its_page() {
    let mut letters = [ASCII_LETTER; 7];
    let alone = a_line_of_gaps_in_one_group(&letters, PAGE_GAP);
    assert_eq!(alone.word_gap, None);
    letters[3] = ASCII_DIGIT;
    let beside = a_line_of_gaps_in_one_group(&letters, PAGE_GAP);
    assert_eq!(beside.word_gap, None);
}

#[test]
fn a_line_whose_every_gap_touches_a_digit_does_not_take_the_word_gap_of_its_page() {
    let mut mixed = [ASCII_DIGIT; 7];
    mixed[3] = ASCII_LETTER;
    assert_eq!(a_line_of_gaps_in_one_group(&mixed, PAGE_GAP).word_gap, None);
}

#[test]
fn a_line_with_letters_reports_its_word_gaps_for_the_page() {
    let (linker, _) = word_then_digits(&[25, 25], 13);
    let words = linker.spacing.words;
    assert!(words.mean() > 0, "{words:?}");
    assert!(words.mean() <= 1000 * 9 / 10);
}

#[test]
fn digits_alone_do_not_report_word_gaps_for_the_page() {
    let apart: Vec<(i32, i32)> = (0..5).map(|at| (at * 32, at * 32 + 12)).collect();
    assert_eq!(
        digits_beside_a_page(&apart, PAGE_GAP).words,
        WordGaps::default()
    );
}

#[test]
fn an_oversize_mark_at_the_start_of_a_line_keeps_its_word_spaces() {
    let words: [&[(i32, i32)]; 8] = [
        &[(117, 159), (162, 203), (204, 246)],
        &[(264, 297), (304, 346), (351, 384)],
        &[(406, 440), (448, 489), (491, 533)],
        &[(548, 589), (593, 628)],
        &[(648, 683), (691, 732), (736, 769)],
        &[(790, 827), (836, 870), (876, 918), (923, 959), (963, 1005)],
        &[(1020, 1060), (1064, 1104), (1107, 1149)],
        &[(1165, 1200), (1207, 1247), (1250, 1292)],
    ];
    let mut items = vec![scored(0, 1, 41, 103, &[(5, GOOD)])];
    items[0].edge.y0 = 0;
    items[0].edge.y1 = 63;
    let mut expected = vec![true];
    for word in words {
        for (at, &(x0, x1)) in word.iter().enumerate() {
            let node = items.len() as u32;
            let mut item = scored(node, node + 1, x0, x1, &[(0, GOOD)]);
            item.edge.y0 = 12;
            item.edge.y1 = 53;
            items.push(item);
            expected.push(at + 1 == word.len());
        }
    }
    expected.pop();
    let path: Vec<usize> = (0..items.len()).collect();
    let spacing = spacing_of(
        &items,
        &path,
        63,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    );
    let linker = kinded(spacing);
    let found: Vec<bool> = items
        .windows(2)
        .map(|pair| {
            let before = Tail {
                class: pair[0].ranked.items[0].class,
                x0: pair[0].edge.x0,
                x1: pair[0].edge.x1,
                pitched: false,
            };
            let gap = linker.gap(before, 0, pair[1].edge.x0, pair[1].edge.x1);
            linker.link(before.class, 0, gap).1
        })
        .collect();
    assert_eq!(found, expected);
}

fn placed_at(y0: i32, y1: i32) -> Placed {
    Placed {
        class: 0,
        kind: Kind::Latin,
        grid: false,
        x0: 0,
        x1: 1,
        y0,
        y1,
    }
}

#[test]
fn one_wide_glyph_taken_for_a_digit_does_not_set_the_digit_width_of_a_line() {
    let digit = |wide: i32| Placed {
        kind: Kind::AsciiDigit,
        x1: wide,
        ..placed_at(10, 40)
    };
    assert_eq!(digit_width(&[digit(6), digit(16)]), 16);
    assert_eq!(
        digit_width(&[digit(6), digit(16), digit(15), digit(34)]),
        16
    );
    assert_eq!(digit_width(&[placed_at(10, 40)]), 0);
}

#[test]
fn ascenders_and_descenders_beside_x_height_letters_keep_the_band_of_the_line() {
    let mut found: Vec<Placed> = (0..10).map(|_| placed_at(14, 34)).collect();
    found.push(placed_at(14, 44));
    found.push(placed_at(4, 34));
    assert_eq!(text_height(&found, 40), 40);
}

#[test]
fn a_mark_that_reaches_past_the_text_above_and_below_is_left_out_of_the_band() {
    let mut found = vec![placed_at(0, 63)];
    found.extend((0..8).map(|_| placed_at(12, 53)));
    assert_eq!(text_height(&found, 63), 41);
}

#[test]
fn the_band_of_a_leaning_line_is_measured_along_its_lean() {
    let leaning = |tall: i32| -> Vec<Placed> {
        (0..12)
            .map(|at| Placed {
                x0: 30 * at,
                x1: 30 * at + 20,
                ..placed_at(10 + at, 10 + at + tall)
            })
            .collect()
    };
    assert_eq!(text_height(&leaning(30), 60), 30);
    let mut mixed = leaning(30);
    mixed[5].y0 -= 8;
    mixed[6].y1 += 8;
    let height = text_height(&mixed, 60);
    assert!((44..=47).contains(&height), "{height}");
}

#[test]
fn the_low_marks_at_the_end_of_an_upright_line_give_it_no_lean() {
    let mut line: Vec<Placed> = (0..12)
        .map(|at| Placed {
            x0: 30 * at,
            x1: 30 * at + 20,
            ..placed_at(10, 40)
        })
        .collect();
    for mark in &mut line[9..] {
        mark.y0 = 36;
        mark.y1 = 46;
    }
    assert_eq!(text_height(&line, 60), 36);
}

fn letters_a_column_apart(wide_class: u32) -> Vec<usize> {
    let mut joined = scored(0, 2, 0, 22, &[(wide_class, GOOD)]);
    joined.edge.gap_squared = 4;
    let items = vec![
        scored(0, 1, 0, 10, &[(8, GOOD + 50)]),
        scored(1, 2, 12, 22, &[(8, GOOD + 50)]),
        joined,
    ];
    let reading = beam(&weights(), &kinded(Spacing::default()), &items, 2);
    reading
        .chars
        .iter()
        .map(|&(_, edge)| (edge.to - edge.from) as usize)
        .collect()
}

#[test]
fn two_letters_a_column_apart_are_never_one_ascii_letter() {
    assert_eq!(letters_a_column_apart(8), vec![1, 1]);
    assert_eq!(letters_a_column_apart(9), vec![1, 1]);
}

#[test]
fn pieces_a_column_apart_still_make_one_character_of_another_script() {
    assert_eq!(letters_a_column_apart(0), vec![2]);
    assert_eq!(letters_a_column_apart(2), vec![2]);
}

#[test]
fn a_syllable_after_a_digit_at_the_pitch_of_its_number_is_measured_from_its_advance() {
    let mut spacing = Spacing::new(Some(8), 0, HEIGHT);
    spacing.digit_pitch = 20;
    let linker = kinded(spacing);
    let first = Tail {
        class: ASCII_DIGIT,
        x0: 0,
        x1: 12,
        pitched: false,
    };
    assert!(linker.pitched(Some(first), ASCII_DIGIT, 20, 32));
    let second = Tail {
        class: ASCII_DIGIT,
        x0: 20,
        x1: 32,
        pitched: true,
    };
    let gap = linker.gap(second, 0, 41, 65);
    assert_eq!(gap, 5);
    assert!(!linker.link(ASCII_DIGIT, 0, gap).1);
}

#[test]
fn a_lone_digit_keeps_the_space_after_its_ink() {
    let mut spacing = Spacing::new(Some(8), 0, HEIGHT);
    spacing.digit_pitch = 20;
    let linker = kinded(spacing);
    assert!(!linker.pitched(None, ASCII_DIGIT, 0, 4));
    let lone = Tail {
        class: ASCII_DIGIT,
        x0: 0,
        x1: 4,
        pitched: false,
    };
    let gap = linker.gap(lone, 0, 13, 37);
    assert_eq!(gap, 9);
    assert!(linker.link(ASCII_DIGIT, 0, gap).1);
}

#[test]
fn a_han_character_costs_by_how_rarely_the_page_showed_its_writing_systems() {
    assert_eq!(system_costs([0; 3]), [0; 8]);
    let costs = system_costs([63, 15, 0]);
    assert_eq!((costs[0], costs[7]), (0, 0));
    assert_eq!((costs[1], costs[3], costs[5]), (0, 0, 0));
    assert_eq!((costs[2], costs[6]), (32, 32));
    assert_eq!(costs[4], 96);
}

#[test]
fn a_candidate_pays_for_a_writing_system_that_its_page_does_not_show() {
    let linker = Linker {
        systems: &[1, 4, 7],
        spacing: Spacing {
            system: system_costs([63, 15, 0]),
            ..Spacing::new(None, 0, HEIGHT)
        },
        script_weight: 8,
        ..linker(None, None)
    };
    assert_eq!(linker.script_cost(0), 0);
    assert_eq!(linker.script_cost(1), 48);
    assert_eq!(linker.script_cost(2), 0);
    assert_eq!(linker.script_cost(3), 0);
}

#[test]
fn a_mark_pays_for_its_writing_systems_and_tells_none() {
    let mut systems = [0u8; KINDS.len()];
    systems[IDEOGRAPH as usize] = 4;
    systems[LATIN as usize] = 3;
    let linker = Linker {
        kinds: &KINDS,
        systems: &systems,
        spacing: Spacing {
            system: system_costs([0, 0, 15]),
            ..Spacing::new(None, 0, HEIGHT)
        },
        script_weight: 8,
        ..linker(None, None)
    };
    assert_eq!(linker.systems_told_by(IDEOGRAPH), 4);
    assert_eq!(linker.systems_told_by(LATIN), 0);
    assert_eq!(linker.script_cost(IDEOGRAPH), 0);
    assert_eq!(linker.script_cost(LATIN), 32);
}

fn word_digits_word(digits: [(i32, i32); 2]) -> Spacing {
    let after = digits[1].1 + 22;
    let boxes = [
        (0, 12),
        (15, 27),
        (30, 42),
        (45, 57),
        digits[0],
        digits[1],
        (after, after + 12),
        (after + 15, after + 27),
        (after + 49, after + 61),
    ];
    let classes = [
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_DIGIT,
        ASCII_DIGIT,
        ASCII_LETTER,
        ASCII_LETTER,
        ASCII_LETTER,
    ];
    let (items, path) = path_of_classes(&classes, &boxes);
    spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing::default(),
    )
}

fn pair_spaced(spacing: Spacing, digits: [(i32, i32); 2]) -> bool {
    let linker = kinded(spacing);
    let before = Tail {
        class: ASCII_DIGIT,
        x0: digits[0].0,
        x1: digits[0].1,
        pitched: false,
    };
    let gap = linker.gap(before, ASCII_DIGIT, digits[1].0, digits[1].1);
    linker.link(ASCII_DIGIT, ASCII_DIGIT, gap).1
}

#[test]
fn the_only_digit_pair_of_a_line_is_not_spaced_when_its_wider_digit_fills_the_step() {
    let narrow_then_wide = [(79, 85), (101, 121)];
    let spacing = word_digits_word(narrow_then_wide);
    assert_eq!(spacing.digit_gap, 15, "{spacing:?}");
    assert_eq!(spacing.digit_pitch, 29);
    assert!(!pair_spaced(spacing, narrow_then_wide));
    let two_narrow = [(79, 85), (101, 107)];
    let spacing = word_digits_word(two_narrow);
    assert_eq!(spacing.digit_pitch, 0);
    assert!(pair_spaced(spacing, two_narrow));
}

#[test]
fn a_line_with_one_digit_pair_takes_the_digit_pitch_of_its_page() {
    let two_narrow = [(79, 85), (101, 107)];
    let mut spacing = word_digits_word(two_narrow);
    assert_eq!((spacing.digit_pitch, spacing.digit_step), (0, 22));
    assert_eq!(spacing.pitches.mean(), 0);
    let page_pitch = 22 * 1000 / spacing.height;
    spacing.take_page_pitch(page_pitch);
    assert_eq!(spacing.digit_pitch, page_pitch * spacing.height / 1000);
    assert!(!pair_spaced(spacing, two_narrow));
}

#[test]
fn a_page_pitch_far_from_the_step_of_a_line_is_not_taken() {
    let two_narrow = [(79, 85), (101, 107)];
    for page_step in [14, 30] {
        let mut spacing = word_digits_word(two_narrow);
        spacing.take_page_pitch(page_step * 1000 / spacing.height);
        assert_eq!(spacing.digit_pitch, 0, "{page_step}");
        assert!(pair_spaced(spacing, two_narrow), "{page_step}");
    }
    let mut none = Spacing::new(Some(8), 0, HEIGHT);
    none.take_page_pitch(500);
    assert_eq!(none.digit_pitch, 0);
}

#[test]
fn a_line_reports_the_digit_pitch_it_shows_for_the_page() {
    let spacing = word_digits_word([(79, 85), (101, 121)]);
    assert_eq!(spacing.pitches.mean(), 29 * 1000 / spacing.height);
    let mut kept = spacing;
    kept.take_page_pitch(600);
    assert_eq!(kept.digit_pitch, 29);
}

fn short_line(page: PageSpacing) -> (Spacing, [(i32, i32); 4]) {
    let boxes = [(0, 30), (34, 62), (68, 82), (96, 124)];
    let (items, path) = path_of_class(0, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        40,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        page,
    );
    (spacing, boxes)
}

fn syllables_spaced(spacing: Spacing, boxes: &[(i32, i32)], at: usize) -> bool {
    let linker = kinded(spacing);
    let before = Tail {
        class: 0,
        x0: boxes[at - 1].0,
        x1: boxes[at - 1].1,
        pitched: false,
    };
    let gap = linker.gap(before, 0, boxes[at].0, boxes[at].1);
    linker.link(0, 0, gap).1
}

#[test]
fn a_line_with_too_few_syllables_is_measured_by_the_pitch_of_its_page() {
    let (alone, boxes) = short_line(PageSpacing::default());
    assert_eq!(alone.pitch, 0);
    assert!(syllables_spaced(alone, &boxes, 3));
    let shown = 34 * 1000 / alone.height;
    let (beside, boxes) = short_line(PageSpacing {
        syllable_pitch: shown,
        ..PageSpacing::default()
    });
    assert_eq!(beside.pitch, shown * beside.height / 1000);
    for at in 1..4 {
        assert!(!syllables_spaced(beside, &boxes, at), "{at}");
    }
    assert_eq!(beside.syllables.mean(), 0);
}

#[test]
fn a_line_that_shows_the_pitch_of_its_syllables_keeps_it_and_reports_it() {
    let boxes: Vec<(i32, i32)> = (0..7).map(|at| (at * 34, at * 34 + 28)).collect();
    let (items, path) = path_of_class(0, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        40,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing {
            syllable_pitch: 1200,
            ..PageSpacing::default()
        },
    );
    assert_eq!(spacing.pitch, 34);
    assert_eq!(spacing.syllables.mean(), 34 * 1000 / spacing.height);
}

#[test]
fn a_line_with_no_syllable_takes_no_pitch_from_its_page() {
    let boxes = [(0, 12), (15, 27), (30, 42), (64, 76)];
    let (items, path) = path_of_class(ASCII_LETTER, &boxes);
    let spacing = spacing_of(
        &items,
        &path,
        HEIGHT,
        &KINDS,
        Bearings::default(),
        [0; crate::script::KINDS],
        PageSpacing {
            syllable_pitch: 850,
            ..PageSpacing::default()
        },
    );
    assert_eq!(spacing.pitch, 0);
}

#[test]
fn the_first_character_of_a_line_goes_on_from_the_line_above_or_pays_for_the_end_of_its_word() {
    let bytes = bigrams(&[(4, 1, 15), (0, 1, 2), (4, 2, 1), (0, 2, 15)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let alone = linker(Some(&model), Some(8));
    let under = Linker {
        above: Some(0),
        ..linker(Some(&model), Some(8))
    };
    assert_eq!(alone.start(1), alone.lm(4, 1));
    assert_eq!(under.start(1), under.lm(0, 1));
    assert!(under.start(1) < alone.start(1));
    assert_eq!(under.start(2), under.end(0) + alone.start(2));
    assert!(under.start(2) < under.lm(0, 2));
    let silent = Linker {
        above: Some(0),
        ..linker(None, Some(8))
    };
    assert_eq!(silent.start(1), 0);
}

#[test]
fn full_width_characters_on_a_line_with_cells_are_measured_between_their_cells() {
    const MARK: u32 = 2;
    const IDEOGRAPH: u32 = 3;
    const LATIN: u32 = 4;
    let mut milli = [0i16; 20];
    milli[4..6].copy_from_slice(&[100, 600]);
    milli[6..8].copy_from_slice(&[100, 100]);
    let bearings = sides::<20, 40>(milli);
    let on = |cells: bool| Linker {
        bearings: Bearings::over(&bearings),
        spacing: Spacing {
            cells,
            ..Spacing::new(Some(7), 0, 40)
        },
        ..kinded(Spacing::default())
    };
    let tail = |class: u32| Tail {
        class,
        x0: 0,
        x1: 10,
        pitched: false,
    };
    assert_eq!(on(true).gap(tail(MARK), IDEOGRAPH, 44, 80), 6);
    assert_eq!(on(true).gap(tail(IDEOGRAPH), IDEOGRAPH, 44, 80), 26);
    assert_eq!(on(true).gap(tail(MARK), IDEOGRAPH, 20, 56), 0);
    assert_eq!(on(true).gap(tail(MARK), LATIN, 44, 80), 34);
    assert_eq!(on(false).gap(tail(MARK), IDEOGRAPH, 44, 80), 34);
    let wide = on(true).spacing.wide_gap;
    assert!(!on(true).link(MARK, IDEOGRAPH, 6).1);
    assert!(on(false).link(MARK, IDEOGRAPH, 34).1 == (34 >= wide));
}

#[test]
fn a_line_has_cells_when_its_first_reading_shows_an_ideographic_character() {
    let cells = |class: u32| {
        let (items, path) = path_of_class(class, &[(0, 10), (12, 22), (24, 34)]);
        spacing_of(
            &items,
            &path,
            HEIGHT,
            &KINDS,
            Bearings::default(),
            [0; crate::script::KINDS],
            PageSpacing::default(),
        )
        .cells
    };
    assert!(cells(2));
    assert!(!cells(0));
    assert!(!cells(4));
    assert!(!cells(6));
}

const JAMO_KINDS: [Kind; 4] = [Kind::AsciiLetter, Kind::Latin, Kind::Neutral, Kind::Hangul];

fn jamo_cost(candidates: &[(u32, i32)], word_gap: i32) -> i64 {
    let items: Vec<Scored> = candidates
        .iter()
        .enumerate()
        .map(|(at, &(class, x0))| scored(at as u32, at as u32 + 1, x0, x0 + 10, &[(class, 60)]))
        .collect();
    let linker = Linker {
        kinds: &JAMO_KINDS,
        apart: [(1, 2), (0, 0)],
        rare: 40,
        dashes: [u32::MAX; 2],
        asterisk: u32::MAX,
        ..linker(None, Some(word_gap))
    };
    let (reading, cost) = beam_with_cost(&weights(), &linker, &items, items.len());
    assert_eq!(reading.chars.len(), candidates.len());
    cost
}

#[test]
fn a_jamo_apart_from_words_gets_the_prior_of_a_rare_class_back() {
    let prior = weights().distance(40);
    let one = weights().distance(60);
    assert_eq!(jamo_cost(&[(1, 0)], 8), one - prior);
    assert_eq!(jamo_cost(&[(1, 0), (2, 12)], 8), 2 * one - prior);
    assert_eq!(jamo_cost(&[(2, 0), (1, 12), (2, 24)], 8), 3 * one - prior);
    assert_eq!(jamo_cost(&[(1, 0), (1, 12)], 8), 2 * one - 2 * prior);
    assert_eq!(jamo_cost(&[(0, 0), (1, 40), (3, 80)], 8), 3 * one - prior);
}

#[test]
fn a_jamo_that_touches_a_character_of_a_word_keeps_the_prior() {
    let one = weights().distance(60);
    assert_eq!(jamo_cost(&[(0, 0), (1, 12)], 8), 2 * one);
    assert_eq!(jamo_cost(&[(1, 0), (0, 12)], 8), 2 * one);
    assert_eq!(jamo_cost(&[(3, 0), (1, 12), (3, 24)], 8), 3 * one);
    assert_eq!(
        jamo_cost(&[(0, 0), (1, 12), (1, 24), (2, 36)], 8),
        4 * one - weights().distance(40)
    );
}

#[test]
fn a_jamo_is_turned_away_as_noise_by_its_distance_without_the_prior() {
    let weights = weights();
    let rare = 100;
    let reject = (weights.reject() / 16) as u32;
    let read = |class: u32, distance: u32| {
        let items = vec![scored(0, 1, 0, 10, &[(class, distance)])];
        let linker = Linker {
            kinds: &JAMO_KINDS,
            apart: [(1, 2), (0, 0)],
            rare,
            ..linker(None, Some(8))
        };
        beam(&weights, &linker, &items, 1).chars.len()
    };
    assert_eq!(read(0, reject - 1), 1);
    assert_eq!(read(0, reject + 1), 0);
    assert_eq!(read(1, reject + rare - 1), 1);
    assert_eq!(read(1, reject + rare + 1), 0);
}

fn piece(at: u32, x0: i32, x1: i32, tall: i32) -> Scored {
    let mut item = scored(at, at + 1, x0, x1, &[]);
    item.edge.y1 = tall;
    item
}

fn read_with_an_end_piece(class: u32, width: i32, cell: i32, tall: i32) -> Vec<u32> {
    let kinds = [Kind::Hangul, Kind::AsciiLetter];
    let items = vec![
        piece(0, 0, width - 4, HEIGHT),
        piece(1, width - 2, width, tall),
        scored(0, 2, 0, width, &[(class, 60)]),
    ];
    let mut linker = Linker {
        kinds: &kinds,
        ..linker(None, Some(8))
    };
    linker.spacing.cell = cell;
    let reading = beam(&weights(), &linker, &items, 2);
    reading.chars.iter().map(|&(class, _)| class).collect()
}

#[test]
fn a_syllable_is_not_read_from_an_edge_that_holds_a_mark_past_its_cell() {
    let mark = HEIGHT / 2 - 1;
    assert_eq!(read_with_an_end_piece(0, HEIGHT, HEIGHT, mark), vec![0]);
    assert!(read_with_an_end_piece(0, HEIGHT + 1, HEIGHT, mark).is_empty());
    assert_eq!(read_with_an_end_piece(1, HEIGHT + 1, HEIGHT, mark), vec![1]);
    assert_eq!(read_with_an_end_piece(0, HEIGHT + 1, 0, mark), vec![0]);
}

#[test]
fn a_wide_syllable_that_ends_in_a_tall_piece_is_read_past_its_cell() {
    let stroke = HEIGHT / 2;
    assert_eq!(
        read_with_an_end_piece(0, HEIGHT + 1, HEIGHT, stroke),
        vec![0]
    );
    assert_eq!(
        read_with_an_end_piece(0, HEIGHT * 2, HEIGHT, HEIGHT),
        vec![0]
    );
}

fn cell_of(widths: &[i32]) -> i32 {
    let kinds = [Kind::Hangul, Kind::AsciiLetter];
    let mut at = 0;
    let items: Vec<Scored> = widths
        .iter()
        .enumerate()
        .map(|(index, &width)| {
            let item = scored(index as u32, index as u32 + 1, at, at + width, &[(0, 60)]);
            at += width + 2;
            item
        })
        .collect();
    let path: Vec<usize> = (0..items.len()).collect();
    spacing::syllable_cell(&items, &path, &kinds, HEIGHT, &|_| (1, 1))
}

#[test]
fn the_syllable_cell_is_as_wide_as_the_line_sets_its_syllables() {
    let stretched = HEIGHT * 2;
    assert_eq!(cell_of(&[HEIGHT, HEIGHT, HEIGHT]), HEIGHT);
    assert_eq!(cell_of(&[HEIGHT / 2, HEIGHT / 2, HEIGHT / 2]), HEIGHT);
    assert_eq!(cell_of(&[stretched, stretched, stretched]), stretched);
    assert_eq!(cell_of(&[HEIGHT, stretched, HEIGHT]), HEIGHT);
    assert_eq!(cell_of(&[]), HEIGHT);
}

#[test]
fn a_line_is_set_in_cells_when_a_cell_character_costs_least_by_its_script() {
    let of_cells = |script| {
        let mut spacing = Spacing::new(None, 0, HEIGHT);
        spacing.script = script;
        spacing.is_set_in_cells()
    };
    assert!(of_cells([64, 0, 48, 0]));
    assert!(!of_cells([0, 64, 48, 0]));
    assert!(!of_cells([64, 48, 0, 0]));
    assert!(!of_cells([64, 48, 48, 0]));
    assert!(!of_cells([0, 0, 0, 0]));
}

fn dashes_read_between(before: u32, after: u32, strokes: usize, serial: bool) -> Vec<u32> {
    let kinds = [
        Kind::AsciiDigit,
        Kind::AsciiLetter,
        Kind::Latin,
        Kind::Hangul,
    ];
    let mut items = vec![scored(0, 1, 0, 16, &[(before, GOOD)])];
    for stroke in 0..strokes as u32 {
        let x0 = 18 + 14 * stroke as i32;
        let mut dash = scored(
            1 + stroke,
            2 + stroke,
            x0,
            x0 + 12,
            &[(2, GOOD), (3, GOOD + 1)],
        );
        dash.ranked.farther_dash = 2 * GOOD;
        items.push(dash);
    }
    let end = 1 + strokes as u32;
    let x0 = 20 + 14 * strokes as i32;
    items.push(scored(end, end + 1, x0, x0 + 16, &[(after, GOOD)]));
    let mut linker = Linker {
        kinds: &kinds,
        script_weight: 16,
        dashes: [2, 3],
        ..linker(None, Some(8))
    };
    linker.spacing.script = [0, 0, 64, 0];
    linker.spacing.serial = serial;
    let reading = beam(&weights(), &linker, &items, end as usize + 1);
    let classes: Vec<u32> = reading.chars.iter().map(|&(class, _)| class).collect();
    classes[1..classes.len() - 1].to_vec()
}

#[test]
fn a_dash_after_a_digit_keeps_the_distance_of_its_shape_but_in_a_serial() {
    let (digit, letter, nearer, farther) = (0, 1, 2, 3);
    assert_eq!(dashes_read_between(letter, letter, 1, false), [farther]);
    assert_eq!(dashes_read_between(letter, digit, 1, false), [farther]);
    assert_eq!(dashes_read_between(digit, letter, 1, false), [nearer]);
    assert_eq!(dashes_read_between(digit, digit, 1, false), [nearer]);
    assert_eq!(dashes_read_between(digit, digit, 1, true), [farther]);
}

#[test]
fn a_stroke_in_two_pieces_after_a_digit_is_no_cheaper_than_its_shape() {
    let (digit, letter, nearer, farther) = (0, 1, 2, 3);
    assert_eq!(
        dashes_read_between(digit, digit, 2, false),
        [nearer, nearer]
    );
    assert_eq!(
        dashes_read_between(letter, digit, 2, false),
        [farther, farther]
    );
}

#[test]
fn a_number_in_three_parts_with_dashes_between_them_is_a_serial() {
    let glyph = |kind, wide: i32, y0: i32, y1: i32| Placed {
        class: 0,
        kind,
        grid: false,
        x0: 0,
        x1: wide,
        y0,
        y1,
    };
    let set = |glyphs: Vec<(i32, Placed)>| {
        let mut x = 0;
        let mut line = Vec::new();
        for (gap, glyph) in glyphs {
            let wide = glyph.x1;
            x += gap;
            line.push(Placed {
                x0: x,
                x1: x + wide,
                ..glyph
            });
            x += wide;
        }
        line
    };
    let digit = || glyph(Kind::AsciiDigit, 16, 0, 30);
    let dash = || glyph(Kind::Neutral, 12, 14, 18);
    let period = || glyph(Kind::Neutral, 4, 26, 30);
    let letter = || glyph(Kind::AsciiLetter, 16, 0, 30);
    let bracket = || glyph(Kind::WideMark, 10, 0, 30);
    let tight = |glyphs: Vec<Placed>| set(glyphs.into_iter().map(|glyph| (2, glyph)).collect());
    let phone = tight(vec![digit(), digit(), dash(), digit(), dash(), digit()]);
    assert!(holds_a_serial(&phone));
    assert!(!holds_a_serial(&tight(vec![digit(), dash(), digit()])));
    let two_ranges = tight(vec![
        digit(),
        dash(),
        digit(),
        letter(),
        digit(),
        dash(),
        digit(),
    ]);
    assert!(!holds_a_serial(&two_ranges));
    let listed = set(vec![
        (0, digit()),
        (2, dash()),
        (2, digit()),
        (1, period()),
        (12, digit()),
        (2, dash()),
        (2, digit()),
    ]);
    assert!(!holds_a_serial(&listed));
    let wide_digits = set(vec![
        (0, digit()),
        (2, dash()),
        (2, digit()),
        (6, digit()),
        (2, dash()),
        (2, digit()),
    ]);
    assert!(holds_a_serial(&wide_digits));
    let halved = tight(vec![
        digit(),
        dash(),
        digit(),
        dash(),
        bracket(),
        bracket(),
        digit(),
    ]);
    assert!(holds_a_serial(&halved));
    let version = tight(vec![digit(), period(), digit(), period(), digit()]);
    assert!(!holds_a_serial(&version));
    assert!(!holds_a_serial(&[]));
}

#[test]
fn the_class_after_an_asterisk_reads_as_the_first_of_a_word() {
    let bytes = bigrams(&[(0, 1, 15), (4, 1, 2)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let plain = linker(Some(&model), Some(8));
    let marked = Linker {
        asterisk: 0,
        ..plain
    };
    assert!(marked.link(0, 1, 0).0 < plain.link(0, 1, 0).0);
    assert_eq!(marked.link(0, 1, 0).0, plain.start(1));
    assert_eq!(marked.link(2, 1, 0), plain.link(2, 1, 0));
}

#[test]
fn an_underscore_parts_the_words_of_a_name_as_a_space_does() {
    let bytes = bigrams(&[(0, 1, 15), (1, 0, 15), (4, 1, 2), (1, 4, 3)]);
    let model = Bigrams::parse(&bytes, "abcd").unwrap();
    let plain = linker(Some(&model), Some(8));
    let named = Linker {
        underscore: 0,
        ..plain
    };
    assert_eq!(named.link(0, 1, 0), (plain.start(1), false));
    assert_eq!(named.link(1, 0, 0), (plain.end(1), false));
    assert!(named.link(1, 0, 0).0 < plain.link(1, 0, 0).0);
}

#[test]
fn a_letter_as_wide_as_no_digit_of_the_page_is_not_read_as_one() {
    let mut item = scored(0, 1, 0, HEIGHT * 7 / 10, &[(0, 100), (1, 110)]);
    if let Some(found) = item.recognition.as_mut() {
        found.ink = item.edge.region();
    }
    let mut digits = DigitWidths::default();
    let plain = Linker {
        kinds: &[Kind::AsciiDigit, Kind::AsciiLetter],
        numerals: [0; DIGITS],
        ..linker(None, None)
    };
    assert_eq!(beam(&weights(), &plain, &[item], 1).chars[0].0, 0);
    digits.show(0, 400);
    let paged = Linker { digits, ..plain };
    assert_eq!(beam(&weights(), &paged, &[item], 1).chars[0].0, 1);
}
