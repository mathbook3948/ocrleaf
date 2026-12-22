use super::*;

#[test]
fn a_class_reaches_by_what_its_bearing_falls_short_of_the_typical_one_plus_one_deviation() {
    let chars = ['a', 'f', 'o', '가'];
    let found = vec![
        vec![[0.04, 0.04], [0.06, 0.06]],
        vec![[0.03, -0.05], [0.03, 0.03]],
        vec![[0.05, 0.05], [0.05, 0.05]],
        Vec::new(),
    ];
    let reached = reaches(&chars, &found);
    assert_eq!(reached[0], [3, 0]);
    assert_eq!(reached[1], [13, 80]);
    assert_eq!(reached[2], [0, 0]);
    assert_eq!(reached[3], [0, 0]);
}

#[test]
fn a_wide_bearing_gives_no_reach_and_a_very_short_one_stops_at_the_most_a_byte_holds() {
    let chars = ['a', '.', 'j'];
    let found = vec![vec![[0.05, 0.05]], vec![[0.09, 0.2]], vec![[-0.8, 0.05]]];
    let reached = reaches(&chars, &found);
    assert_eq!(reached[1], [0, 0]);
    assert_eq!(reached[2], [255, 0]);
}

#[test]
fn letters_that_no_font_draws_leave_every_class_without_a_typical_bearing_to_fall_short_of() {
    let reached = reaches(&['가'], &[vec![[0.02, 0.02]]]);
    assert_eq!(reached, vec![[0, 0]]);
}

#[test]
fn the_mean_bearing_of_a_class_is_kept_signed_and_whole() {
    let found = vec![
        vec![[0.03, -0.05], [0.05, 0.03]],
        Vec::new(),
        vec![[0.6, -0.4]],
        vec![[40.0, -40.0]],
    ];
    assert_eq!(
        means(&found),
        vec![[40, -10], [0, 0], [600, -400], [i16::MAX, i16::MIN]]
    );
}
