use corpus::SplitMix64;

use super::*;

const CHARS: &str = "!a\u{AC00}\u{4E00}";

fn sample() -> BigramData {
    BigramData {
        chars: CHARS.to_string(),
        bits: 10,
        step: 12,
        params: DecodeParams::default(),
        unigrams: vec![40, 50, 60, 70, 30],
        backoffs: vec![24, 24, 24, 24, 24],
        entries: vec![(0, 1, 2), (1, 2, 9), (4, 1, 15), (2, 3, 1)],
    }
}

#[test]
fn a_written_file_parses_back_and_looks_pairs_up() {
    let bytes = serialize(&sample());
    let parsed = Bigrams::parse(&bytes, CHARS).unwrap();
    assert_eq!(parsed.classes, 4);
    assert_eq!(parsed.space(), 4);
    assert_eq!(parsed.params, DecodeParams::default());
    assert_eq!(parsed.cost(1, 2), 9 * 12);
    assert_eq!(parsed.cost(4, 1), 15 * 12);
    assert_eq!(parsed.unigram_cost(3), 70);
}

#[test]
fn a_pair_that_is_not_stored_backs_off_to_the_unigram() {
    let bytes = serialize(&sample());
    let parsed = Bigrams::parse(&bytes, CHARS).unwrap();
    let missing = [(3, 3), (2, 0), (0, 0), (1, 1)]
        .into_iter()
        .filter(|&(first, second)| parsed.cost(first, second) == parsed.unigram_cost(second) + 24)
        .count();
    assert!(missing >= 3, "{missing}");
}

#[test]
fn a_pair_that_meets_the_cell_of_another_pair_rarely_takes_its_cost() {
    let chars: String = ('a'..='z').chain('A'..='Z').collect();
    let classes = chars.chars().count() as u32;
    let entries: Vec<(u32, u32, u8)> = (0..classes)
        .flat_map(|first| [(first, first, 15), (first, (first + 1) % classes, 15)])
        .collect();
    let data = BigramData {
        chars: chars.clone(),
        bits: MIN_TABLE_BITS,
        step: 12,
        params: DecodeParams::default(),
        unigrams: vec![1; classes as usize + 1],
        backoffs: vec![1; classes as usize + 1],
        entries: entries.clone(),
    };
    let bytes = serialize(&data);
    let parsed = Bigrams::parse(&bytes, &chars).unwrap();
    let mut never_stored = 0;
    let mut taken_for_stored = 0;
    for first in 0..classes {
        for second in 0..classes {
            if entries.contains(&(first, second, 15)) {
                continue;
            }
            never_stored += 1;
            taken_for_stored += u32::from(parsed.cost(first, second) == 15 * 12);
        }
    }
    assert!(never_stored > 2000, "{never_stored}");
    assert!(taken_for_stored * 500 < never_stored, "{taken_for_stored}");
}

#[test]
fn writing_twice_gives_the_same_bytes() {
    assert_eq!(serialize(&sample()), serialize(&sample()));
}

#[test]
fn the_weights_of_a_file_are_read_whatever_characters_it_was_built_for() {
    let data = BigramData {
        params: DecodeParams {
            lambda: 77,
            ..DecodeParams::default()
        },
        ..sample()
    };
    let bytes = serialize(&data);
    assert!(Bigrams::parse(&bytes, "!a").is_err());
    assert_eq!(Bigrams::params_of(&bytes).unwrap(), data.params);
    assert_eq!(
        Bigrams::params_of(&bytes[..8]).unwrap_err(),
        BigramError::Header
    );
}

#[test]
fn a_file_for_other_characters_is_refused() {
    let bytes = serialize(&sample());
    assert_eq!(
        Bigrams::parse(&bytes, "!a\u{AC00}\u{4E01}").unwrap_err(),
        BigramError::Classes
    );
    assert_eq!(
        Bigrams::parse(&bytes, "!a").unwrap_err(),
        BigramError::Classes
    );
}

#[test]
fn cut_or_extended_files_are_refused() {
    let bytes = serialize(&sample());
    for length in [0, 7, HEADER_LEN - 1, HEADER_LEN, bytes.len() - 1] {
        assert!(Bigrams::parse(&bytes[..length], CHARS).is_err(), "{length}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(
        Bigrams::parse(&longer, CHARS).unwrap_err(),
        BigramError::Layout
    );
}

fn set_field(bytes: &mut [u8], slot: usize, value: u32) {
    bytes[8 + 4 * slot..12 + 4 * slot].copy_from_slice(&value.to_le_bytes());
}

#[test]
fn numbers_outside_their_ranges_are_refused() {
    let bytes = serialize(&sample());
    for (slot, value) in [
        (0, 0),
        (0, MAX_CLASSES as u32 + 1),
        (2, MIN_TABLE_BITS - 1),
        (2, MAX_TABLE_BITS + 1),
        (3, 0),
        (3, MAX_COST + 1),
        (4, MAX_WEIGHT + 1),
        (10, u32::MAX),
    ] {
        let mut broken = bytes.clone();
        set_field(&mut broken, slot, value);
        assert!(Bigrams::parse(&broken, CHARS).is_err(), "{slot} {value}");
    }
}

#[test]
fn the_extremes_of_every_accepted_range_look_up_without_overflow() {
    let bytes = serialize(&sample());
    for (slot, value) in [
        (3, MAX_COST),
        (4, MAX_WEIGHT),
        (5, MAX_WEIGHT),
        (6, MAX_WEIGHT),
        (7, 0),
        (8, MAX_WEIGHT),
        (9, MAX_WEIGHT),
        (10, MAX_WEIGHT),
    ] {
        let mut changed = bytes.clone();
        set_field(&mut changed, slot, value);
        let parsed = Bigrams::parse(&changed, CHARS).unwrap();
        for first in 0..6 {
            for second in 0..6 {
                assert!(parsed.cost(first, second) <= 15 * MAX_COST + 255 + MAX_COST);
            }
        }
    }
}

#[test]
fn seeded_byte_flips_never_panic() {
    let bytes = serialize(&sample());
    let mut rng = SplitMix64::new(0xB16A);
    let (mut accepted, mut refused) = (0, 0);
    for _ in 0..400 {
        let mut broken = bytes.clone();
        for _ in 0..1 + rng.below(3) {
            let at = rng.below(broken.len() as u32) as usize;
            broken[at] ^= 1 << rng.below(8);
        }
        match Bigrams::parse(&broken, CHARS) {
            Ok(parsed) => {
                accepted += 1;
                for first in 0..6 {
                    for second in 0..6 {
                        parsed.cost(first, second);
                    }
                }
            }
            Err(_) => refused += 1,
        }
    }
    assert!(accepted > 0 && refused > 0, "{accepted} {refused}");
}

#[test]
fn tokens_past_the_space_count_as_the_space() {
    let bytes = serialize(&sample());
    let parsed = Bigrams::parse(&bytes, CHARS).unwrap();
    assert_eq!(parsed.cost(u32::MAX, 1), parsed.cost(4, 1));
    assert_eq!(parsed.cost(1, u32::MAX), parsed.cost(1, 4));
}

#[test]
fn a_class_at_the_largest_cost_is_unseen() {
    let mut data = sample();
    data.unigrams = vec![40, 255, 60, 70, 30];
    let bytes = serialize(&data);
    let parsed = Bigrams::parse(&bytes, CHARS).unwrap();
    assert!(parsed.is_unseen(1));
    assert!(!parsed.is_unseen(0));
    assert!(!parsed.is_unseen(4));
}

#[test]
fn replacing_the_weights_keeps_everything_else() {
    let params = DecodeParams {
        lambda: 96,
        unseen: 2000,
        ..DecodeParams::default()
    };
    let replaced = with_params(&serialize(&sample()), CHARS, params).unwrap();
    assert_eq!(replaced, serialize(&BigramData { params, ..sample() }));
    assert_eq!(
        with_params(&serialize(&sample()), "!a", params).unwrap_err(),
        BigramError::Classes
    );
}
