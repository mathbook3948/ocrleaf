use super::*;

#[test]
fn blocks_give_their_kinds() {
    assert_eq!(kind_of('한'), Kind::Hangul);
    assert_eq!(kind_of('ㅏ'), Kind::Latin);
    assert_eq!(kind_of('語'), Kind::Ideographic);
    assert_eq!(kind_of('ひ'), Kind::Ideographic);
    assert_eq!(kind_of('カ'), Kind::Ideographic);
    assert_eq!(kind_of('。'), Kind::Ideographic);
    assert_eq!(kind_of('，'), Kind::Ideographic);
    assert_eq!(kind_of('５'), Kind::WideDigit);
    assert_eq!(kind_of('Ａ'), Kind::WideLetter);
    assert_eq!(kind_of('ｚ'), Kind::WideLetter);
    assert_eq!(kind_of('＠'), Kind::Ideographic);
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
fn full_width_forms_count_with_the_ideographs_of_a_page() {
    let mut tally = Tally::default();
    tally.add("ＡＢ５", 1);
    assert_eq!(tally.prior(8), [0, 8, 0, 0]);
}

#[test]
fn ascii_letters_and_digits_have_full_width_twins() {
    assert_eq!(wide_form('N'), Some('Ｎ'));
    assert_eq!(wide_form('z'), Some('ｚ'));
    assert_eq!(wide_form('7'), Some('７'));
    assert_eq!(wide_form(','), None);
    assert_eq!(wide_form('é'), None);
}

#[test]
fn ascii_digits_take_no_side_in_the_script_of_a_page() {
    let mut tally = Tally::default();
    tally.add("2026", 1);
    assert_eq!(tally.prior(8), [0; KINDS]);
}
