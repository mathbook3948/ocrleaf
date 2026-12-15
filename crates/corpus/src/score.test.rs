use super::*;

#[test]
fn identical_text_has_no_errors() {
    assert_eq!(char_error_rate("hello world", "hello world"), 0.0);
}

#[test]
fn whitespace_does_not_count() {
    assert_eq!(char_error_rate("a b\nc", "abc"), 0.0);
    assert_eq!(char_error_rate("한국어 문서", "한국어문서"), 0.0);
}

#[test]
fn one_substitution_in_four_is_a_quarter() {
    assert_eq!(char_error_rate("abcd", "abxd"), 0.25);
}

#[test]
fn insertions_and_deletions_count_and_can_pass_one() {
    assert_eq!(char_error_rate("ab", "abcd"), 1.0);
    assert_eq!(char_error_rate("abcd", "ab"), 0.5);
    assert_eq!(char_error_rate("a", "xyz"), 3.0);
}

#[test]
fn empty_reference_is_zero_or_one() {
    assert_eq!(char_error_rate("", ""), 0.0);
    assert_eq!(char_error_rate(" ", "a"), 1.0);
}

#[test]
fn cjk_is_compared_by_scalar_value() {
    assert_eq!(char_error_rate("日本語", "日本誤"), 1.0 / 3.0);
    assert_eq!(char_error_rate("ＡＢ", "AB"), 1.0);
}

#[test]
fn all_words_found_in_order_is_one() {
    assert_eq!(word_accuracy("the quick fox", "the quick fox"), 1.0);
}

#[test]
fn missing_and_misordered_words_lower_the_score() {
    assert_eq!(word_accuracy("one two three four", "one three four"), 0.75);
    assert_eq!(word_accuracy("a b", "b a"), 0.5);
    assert_eq!(word_accuracy("a b", ""), 0.0);
}

#[test]
fn extra_words_do_not_lower_the_score() {
    assert_eq!(word_accuracy("a b", "a x b y"), 1.0);
}

#[test]
fn no_reference_words_score_one() {
    assert_eq!(word_accuracy("  ", "anything"), 1.0);
}

#[test]
fn line_recall_needs_half_overlap() {
    let truth = [
        Rect::new(0.0, 0.0, 10.0, 10.0),
        Rect::new(0.0, 20.0, 10.0, 30.0),
    ];
    let predicted = [
        Rect::new(0.0, 0.0, 10.0, 6.0),
        Rect::new(0.0, 20.0, 10.0, 24.0),
    ];
    assert_eq!(line_recall(&truth, &predicted), 0.5);
    assert_eq!(line_recall(&truth, &[]), 0.0);
    assert_eq!(line_recall(&truth, &truth), 1.0);
    assert_eq!(line_recall(&[], &truth), 1.0);
}

#[test]
fn skew_error_is_the_angle_distance() {
    assert_eq!(skew_error(5.0, 3.0), 2.0);
    assert_eq!(skew_error(-2.0, 2.0), 4.0);
    assert_eq!(skew_error(0.0, 180.0), 0.0);
    assert_eq!(skew_error(89.0, -89.0), 2.0);
}

#[test]
fn one_box_over_two_lines_counts_once() {
    let truth = [
        Rect::new(0.0, 0.0, 100.0, 10.0),
        Rect::new(0.0, 10.0, 100.0, 20.0),
    ];
    let merged = [Rect::new(0.0, 0.0, 100.0, 20.0)];
    assert_eq!(line_recall(&truth, &merged), 0.5);
}

#[test]
fn the_edit_script_costs_what_the_error_rate_counts() {
    let ops = align("ab cd", "axdd");
    let cost = ops
        .iter()
        .filter(|op| !matches!(op, EditOp::Keep(_)))
        .count();
    assert_eq!(cost, 2);
    assert!(ops.contains(&EditOp::Replace('b', 'x')));
    assert_eq!(char_error_rate("ab cd", "axdd") * 4.0, cost as f64);
}

#[test]
fn the_edit_script_names_drops_and_additions() {
    assert_eq!(
        align("abc", "ac"),
        vec![EditOp::Keep('a'), EditOp::Drop('b'), EditOp::Keep('c')]
    );
    assert_eq!(
        align("ac", "abc"),
        vec![EditOp::Keep('a'), EditOp::Add('b'), EditOp::Keep('c')]
    );
}
