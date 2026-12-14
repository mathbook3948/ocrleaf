use super::*;

#[test]
fn the_text_holds_every_letter_the_same_number_of_times_and_repeats_for_a_seed() {
    let letters = ['a', 'b', 'c', 'd', 'e', 'f', 'g'];
    let text = shuffled_text(&letters, 5);
    assert_eq!(text, shuffled_text(&letters, 5));
    assert_ne!(text, shuffled_text(&letters, 6));
    for letter in letters {
        assert_eq!(text.chars().filter(|&c| c == letter).count(), REPEATS);
    }
}

#[test]
fn words_have_a_bounded_length() {
    let letters: Vec<char> = ('a'..='z').collect();
    for word in shuffled_text(&letters, 1).split(' ') {
        let length = word.chars().count() as u32;
        assert!(length <= MIN_WORD + WORD_SPREAD, "{word}");
    }
}
