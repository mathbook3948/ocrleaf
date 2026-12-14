use super::*;

fn unit(c: char) -> f32 {
    if is_cjk(c) { 2.0 } else { 1.0 }
}

#[test]
fn latin_text_breaks_at_spaces() {
    let lines = wrap("aaa bbb ccc ddd", 8.0, &unit);
    assert_eq!(lines, vec!["aaa bbb", "ccc ddd"]);
}

#[test]
fn a_long_word_is_cut_when_no_space_fits() {
    let lines = wrap("abcdefghij", 4.0, &unit);
    assert_eq!(lines, vec!["abcd", "efgh", "ij"]);
}

#[test]
fn cjk_text_breaks_between_any_two_characters() {
    let lines = wrap("가나다라마바사", 6.0, &unit);
    assert_eq!(lines, vec!["가나다", "라마바", "사"]);
}

#[test]
fn closing_punctuation_never_starts_a_line() {
    let lines = wrap("가나다。라마", 6.0, &unit);
    assert_eq!(lines, vec!["가나", "다。라", "마"]);
}

#[test]
fn mixed_text_keeps_latin_words_whole() {
    let lines = wrap("가나 abc def 다", 8.0, &unit);
    assert_eq!(lines, vec!["가나 abc", "def 다"]);
}

#[test]
fn no_line_is_empty_or_ends_with_a_space() {
    for line in wrap("one  two   three four five six", 9.0, &unit) {
        assert!(!line.is_empty() && !line.ends_with(' ') && !line.starts_with(' '));
    }
}
