use ocrleaf::build::Bigrams;
use ocrleaf::build::DecodeParams;
use ocrleaf::build::serialize_bigrams;

use super::*;

const CHARS: &str = "abc";

fn class(c: char) -> Option<u32> {
    CHARS.find(c).map(|at| at as u32)
}

fn counts() -> Counts {
    let mut counts = Counts::new(3);
    for _ in 0..40 {
        counts.add_line("ab ab ab", &class, &|_| true, 1.0);
        counts.add_line("ac", &class, &|_| true, 1.0);
    }
    counts.add_line("ba", &class, &|_| true, 1.0);
    counts
}

#[test]
fn common_pairs_cost_less_than_rare_ones() {
    let data = counts().build(CHARS.to_string(), DecodeParams::default());
    let bytes = serialize_bigrams(&data);
    let bigrams = Bigrams::parse(&bytes, CHARS).unwrap();
    let after_a = |next: u32| bigrams.cost(0, next);
    assert!(after_a(1) < after_a(2), "{} {}", after_a(1), after_a(2));
    assert!(after_a(2) < after_a(0));
}

#[test]
fn the_space_token_is_counted() {
    let data = counts().build(CHARS.to_string(), DecodeParams::default());
    let bytes = serialize_bigrams(&data);
    let bigrams = Bigrams::parse(&bytes, CHARS).unwrap();
    let space = bigrams.space();
    assert!(bigrams.cost(1, space) < bigrams.cost(0, space));
}

#[test]
fn building_twice_gives_the_same_bytes() {
    let build = || serialize_bigrams(&counts().build(CHARS.to_string(), DecodeParams::default()));
    assert_eq!(build(), build());
}

#[test]
fn unknown_characters_break_the_context() {
    let mut counts = Counts::new(3);
    counts.add_line("a?b", &class, &|_| true, 1.0);
    assert_eq!(counts.pair_count(), 2);
}

#[test]
fn a_class_the_corpus_showed_twice_however_rarely_is_not_unseen() {
    let mut counts = Counts::new(3);
    counts.add_line("a", &class, &|_| true, 1.0e9);
    counts.add_line("b", &class, &|_| true, 1.0);
    counts.add_line("c", &class, &|_| true, 1.0);
    counts.add_line("c", &class, &|_| true, 1.0);
    let data = counts.build(CHARS.to_string(), DecodeParams::default());
    let bytes = serialize_bigrams(&data);
    let bigrams = Bigrams::parse(&bytes, CHARS).unwrap();
    assert!(!bigrams.is_unseen(2));
    assert!(bigrams.is_unseen(1));
    assert!(bigrams.unigram_cost(2) < bigrams.unigram_cost(1));
}

#[test]
fn a_class_shown_only_in_text_of_another_language_is_unseen() {
    let mut counts = Counts::new(3);
    for _ in 0..3 {
        counts.add_line("ab", &class, &|_| true, 1.0);
        counts.add_line("ac", &class, &|c| c != 'c', 1.0);
    }
    let data = counts.build(CHARS.to_string(), DecodeParams::default());
    let bytes = serialize_bigrams(&data);
    let bigrams = Bigrams::parse(&bytes, CHARS).unwrap();
    assert!(!bigrams.is_unseen(1));
    assert!(bigrams.is_unseen(2));
}

#[test]
fn a_pair_too_rare_for_a_cell_is_left_to_the_backoff_when_that_is_nearer() {
    let mut counts = Counts::new(3);
    for _ in 0..100_000 {
        counts.add_line("ab", &class, &|_| true, 1.0);
    }
    for _ in 0..2 {
        counts.add_line("ac", &class, &|_| true, 1.0);
    }
    for _ in 0..600 {
        counts.add_line("c", &class, &|_| true, 1.0);
    }
    let data = counts.build(CHARS.to_string(), DecodeParams::default());
    assert!(
        data.entries
            .iter()
            .all(|&(first, second, _)| (first, second) != (0, 2))
    );
    let bytes = serialize_bigrams(&data);
    let bigrams = Bigrams::parse(&bytes, CHARS).unwrap();
    assert!(bigrams.cost(0, 2) > 15 * STEP, "{}", bigrams.cost(0, 2));
    assert!(bigrams.cost(0, 1) < STEP * 2);
}
