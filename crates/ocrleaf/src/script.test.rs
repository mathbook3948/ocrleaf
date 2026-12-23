use super::*;

#[test]
fn blocks_give_their_kinds() {
    assert_eq!(kind_of('한'), Kind::Hangul);
    assert_eq!(kind_of('ㅏ'), Kind::Latin);
    assert_eq!(kind_of('語'), Kind::Ideographic);
    assert_eq!(kind_of('ひ'), Kind::Ideographic);
    assert_eq!(kind_of('カ'), Kind::Ideographic);
    assert_eq!(kind_of('。'), Kind::Ideographic);
    assert_eq!(kind_of('，'), Kind::WideMark);
    assert_eq!(kind_of('５'), Kind::WideDigit);
    assert_eq!(kind_of('Ａ'), Kind::WideLetter);
    assert_eq!(kind_of('ｚ'), Kind::WideLetter);
    assert_eq!(kind_of('＠'), Kind::WideMark);
    assert_eq!(kind_of('a'), Kind::AsciiLetter);
    assert_eq!(kind_of('5'), Kind::AsciiDigit);
    assert_eq!(kind_of(','), Kind::Neutral);
    assert_eq!(kind_of('('), Kind::Neutral);
    assert_eq!(kind_of('é'), Kind::Latin);
}

#[test]
fn a_tally_gives_the_shares_of_the_page_as_pseudo_counts() {
    let mut tally = Tally::default();
    assert_eq!(tally.prior(16), [0; 4]);
    tally.add("한국어 abc 日本 12, (3)", 1000);
    assert_eq!(tally.prior(8), [3, 2, 3, 0]);
    tally.add(&"한".repeat(1000), 1000);
    assert_eq!(tally.prior(16), [16, 0, 0, 0]);
}

#[test]
fn a_tally_counts_what_was_read_with_confidence_more_than_what_was_not() {
    let mut tally = Tally::default();
    tally.add("abcd", 800);
    tally.add("한국어한국어한국어한국어", 100);
    let prior = tally.prior(10);
    assert!(prior[Kind::Latin.index()] > prior[Kind::Hangul.index()]);
}

#[test]
fn full_width_letters_count_as_letters_and_full_width_digits_take_no_side_in_a_page() {
    let mut tally = Tally::default();
    tally.add("ＡＢ５", 1);
    assert_eq!(tally.prior(8), [0, 0, 8, 0]);
    tally.add("＠", 1);
    assert_eq!(tally.prior(8), [0, 0, 8, 0]);
    tally.add("語", 1);
    assert_eq!(tally.prior(9), [0, 3, 6, 0]);
}

#[test]
fn ascii_letters_and_digits_and_full_width_ones_are_twins_of_each_other() {
    assert_eq!(twin_of('N'), Some('Ｎ'));
    assert_eq!(twin_of('z'), Some('ｚ'));
    assert_eq!(twin_of('7'), Some('７'));
    assert_eq!(twin_of('Ｎ'), Some('N'));
    assert_eq!(twin_of('７'), Some('7'));
    assert_eq!(twin_of(','), None);
    assert_eq!(twin_of('é'), None);
    assert_eq!(twin_of('＠'), Some('@'));
    assert_eq!(twin_of('：'), Some(':'));
    assert_eq!(twin_of('。'), None);
}

#[test]
fn a_twin_keeps_the_script_of_its_letter_or_digit_in_either_form() {
    assert_eq!(Kind::WideLetter.index(), Kind::AsciiLetter.index());
    assert_eq!(Kind::WideDigit.index(), Kind::AsciiDigit.index());
    assert_ne!(Kind::WideLetter.index(), Kind::Ideographic.index());
    assert_ne!(Kind::WideLetter.index(), Kind::WideDigit.index());
}

#[test]
fn ascii_digits_take_no_side_in_the_script_of_a_page() {
    let mut tally = Tally::default();
    tally.add("2026", 1);
    assert_eq!(tally.prior(8), [0; KINDS]);
}

#[test]
fn a_full_width_mark_pays_as_ideographic_and_tells_no_script() {
    assert_eq!(Kind::WideMark.index(), Kind::Ideographic.index());
    assert!(Kind::WideMark.is_ideographic());
    assert!(!Kind::WideMark.tells_script());
    assert!(Kind::Ideographic.tells_script());
    assert!(!Kind::Neutral.tells_script());
    let mut tally = Tally::default();
    tally.add("가나다：（）", 1);
    let prior = tally.prior(16);
    assert_eq!(prior[Kind::Hangul.index()], 16);
    assert_eq!(prior[Kind::Ideographic.index()], 0);
}

#[test]
fn a_text_counts_only_the_han_characters_that_not_every_system_writes() {
    let mut systems = Systems::default();
    for marks in [0, 7, 1, 1, 5, 6, 2] {
        systems.add(marks);
    }
    assert_eq!(systems.prior(1, 16), [3, 2, 2]);
    assert!(!tells_system(0) && !tells_system(7));
    assert!((1..7).all(tells_system));
}

#[test]
fn a_page_counts_a_word_by_how_sure_its_reading_is() {
    let mut sure = Systems::default();
    sure.add(1);
    sure.add(1);
    let mut doubtful = Systems::default();
    doubtful.add(4);
    let mut page = Systems::default();
    page.take(sure, 900);
    page.take(doubtful, 400);
    assert_eq!(page.prior(1000, 16), [2, 0, 0]);
    page.take(doubtful, 400);
    assert_eq!(page.prior(1000, 16), [2, 0, 1]);
}

#[test]
fn a_long_page_holds_its_writing_system_no_harder_than_its_mass() {
    let mut line = Systems::default();
    for _ in 0..40 {
        line.add(1);
    }
    for _ in 0..10 {
        line.add(4);
    }
    let mut page = Systems::default();
    page.take(line, 1000);
    assert_eq!(page.prior(1000, 64), [40, 0, 10]);
    assert_eq!(page.prior(1000, 16), [16, 0, 4]);
    assert_eq!(page.prior(1000, 40), [40, 0, 10]);
}

#[test]
fn a_page_sets_its_marks_in_the_middle_when_it_has_shown_traditional_chinese() {
    let han = [0, 12, 4, 0];
    assert!(sets_marks_in_the_middle(han, [0, 16, 16]));
    assert!(sets_marks_in_the_middle(han, [2, 16, 9]));
    assert!(!sets_marks_in_the_middle(han, [0, 0, 0]));
    assert!(!sets_marks_in_the_middle(han, [16, 16, 16]));
    assert!(!sets_marks_in_the_middle(han, [0, 16, 17]));
    assert!(!sets_marks_in_the_middle(han, [16, 3, 0]));
}

#[test]
fn a_han_character_on_a_page_of_another_script_does_not_place_its_marks() {
    for shown in [[0, 1, 15, 0], [15, 1, 0, 0], [0, 8, 8, 0], [0, 0, 0, 0]] {
        assert!(!sets_marks_in_the_middle(shown, [0, 1, 1]), "{shown:?}");
    }
    assert!(sets_marks_in_the_middle([0, 9, 7, 0], [0, 1, 1]));
}

#[test]
fn a_katakana_middle_dot_is_no_evidence_of_a_script() {
    let mut tally = Tally::default();
    tally.add("\u{C2DC}\u{30FB}\u{AD70}\u{30FB}\u{AD6C}", 1);
    assert_eq!(tally.prior(12), [12, 0, 0, 0]);
}
