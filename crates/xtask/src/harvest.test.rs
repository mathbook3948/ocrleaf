use super::*;

#[test]
fn the_text_holds_every_letter_the_same_number_of_times_and_repeats_for_a_seed() {
    let letters = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
    let text = shuffled_text(&letters, 5, REPEATS);
    assert_eq!(text, shuffled_text(&letters, 5, REPEATS));
    assert_ne!(text, shuffled_text(&letters, 6, REPEATS));
    for letter in letters {
        assert_eq!(text.chars().filter(|&c| c == letter).count(), REPEATS);
    }
}

#[test]
fn words_have_a_bounded_length() {
    let letters: Vec<char> = ('a'..='z').collect();
    for word in shuffled_text(&letters, 1, REPEATS).split(' ') {
        let length = word.chars().count() as u32;
        assert!(length <= MIN_WORD + WORD_SPREAD, "{word}");
    }
}

#[test]
fn the_committed_design_is_the_listed_constants() {
    let design = Design::committed();
    assert_eq!(design.point_sizes, POINT_SIZES);
    assert_eq!(design.repeats, REPEATS);
    assert!(design.kana);
}

#[test]
fn the_repeat_count_sets_how_often_each_letter_appears() {
    let letters = ['a', 'b', 'c'];
    for repeats in [1, 2, 7] {
        let text = shuffled_text(&letters, 3, repeats);
        assert_eq!(text.chars().filter(|&c| c == 'b').count(), repeats);
    }
}
