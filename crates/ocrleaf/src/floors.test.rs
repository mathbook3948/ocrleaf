use super::*;

#[test]
fn a_share_under_a_floor_is_missed_and_one_on_it_is_not() {
    let counts = [(955, 1000), (975, 1000), (895, 1000), (974, 1000), (0, 0)];
    assert_eq!(missed_floors("clean", &counts), vec![("latin", 97.4, 97.5)]);
}

#[test]
fn a_profile_without_floors_misses_none() {
    assert!(missed_floors("photo", &[(0, 1); 5]).is_empty());
}

#[test]
fn every_character_falls_under_one_of_the_scripts() {
    for (c, script) in [
        ('한', "hangul"),
        ('漢', "hanzi"),
        ('か', "kana"),
        ('Q', "latin"),
        ('7', "latin"),
        ('、', "punct"),
    ] {
        assert_eq!(script_of(c), script);
    }
}
