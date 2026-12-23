use super::*;

const SAMPLE: &str = "<U4E00> \\xB0\\xA1 |0\n<U4E01> \\xB0\\xA2 |1\n<U0041> \\x41 |0\n<UE2D8> \\xF7\\xFA |0\n<U4E03> \\xA4\\x40 |3\n# comment\n";

#[test]
fn ucm_rows_are_parsed() {
    let rows = parse_ucm(SAMPLE);
    assert_eq!(rows.len(), 5);
    assert_eq!(rows[0].bytes, vec![0xB0, 0xA1]);
    assert_eq!(rows[1].precision, 1);
    assert_eq!(rows[2].bytes, vec![0x41]);
}

#[test]
fn gb2312_keeps_round_trip_hanzi_in_the_two_byte_area() {
    let set = gb2312_hanzi(&parse_ucm(SAMPLE));
    assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![0x4E00]);
}

#[test]
fn big5_takes_the_common_and_less_common_ranges() {
    let set = big5_hanzi(&parse_ucm(SAMPLE));
    assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![0x4E00, 0x4E03]);
}

#[test]
fn extras_hold_every_syllable_and_ascii_symbol() {
    let set = extras();
    assert!((0xAC00..=0xD7A3).all(|c| set.contains(&c)));
    assert!((0x21..=0x7E).all(|c| set.contains(&c)));
    assert!(set.contains(&0x3001) && set.contains(&0x3002));
    assert!(!set.contains(&0x20));
}

#[test]
fn merging_deduplicates_and_sorts() {
    let a: BTreeSet<u32> = [0x4E00, 0x4E01].into();
    let b: BTreeSet<u32> = [0x4E01, 0x4E02].into();
    let c: BTreeSet<u32> = [0x4E02, 0x4E03].into();
    let extra: BTreeSet<u32> = [0x41, 0xAC00, 0x4E00].into();
    let merged = merge(&a, &b, &c, &extra);
    assert_eq!(merged.hanzi, 4);
    assert_eq!(merged.hangul, 1);
    let mut sorted = merged.chars.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted, merged.chars);
    assert_eq!(merged.chars.len(), 6);
}

#[test]
fn no_forbidden_character_is_written_literally_in_the_set() {
    let set = extras();
    assert!(set.contains(&0xB7) && set.contains(&0x30FB) && set.contains(&0x318D));
}

#[test]
fn a_character_is_marked_with_every_set_that_holds_it() {
    let gb: BTreeSet<u32> = [0x4E00, 0x8D5B].into();
    let big5: BTreeSet<u32> = [0x4E00, 0x8CFD].into();
    let jis: BTreeSet<u32> = [0x4E00, 0x8CFD, 0x5358].into();
    let chars = ['a', '\u{4E00}', '\u{5358}', '\u{8CFD}', '\u{8D5B}'];
    assert_eq!(
        systems_of(&chars, &gb, &big5, &jis),
        [
            0,
            SIMPLIFIED | TRADITIONAL | JAPANESE,
            JAPANESE,
            TRADITIONAL | JAPANESE,
            SIMPLIFIED
        ]
    );
}

#[test]
fn a_kana_is_marked_as_japanese_whatever_set_holds_it() {
    let every: BTreeSet<u32> = [0x3042, 0x30A2, 0x30FB, 0x30FC, 0x4E00].into();
    let chars = ['\u{3042}', '\u{30A2}', '\u{30FB}', '\u{30FC}', '\u{4E00}'];
    assert_eq!(
        systems_of(&chars, &every, &every, &every),
        [
            JAPANESE,
            JAPANESE,
            SIMPLIFIED | TRADITIONAL | JAPANESE,
            JAPANESE,
            SIMPLIFIED | TRADITIONAL | JAPANESE
        ]
    );
    let none = BTreeSet::new();
    assert_eq!(systems_of(&['\u{3042}'], &none, &none, &none), [JAPANESE]);
}

#[test]
fn the_latin_middle_dot_is_marked_as_chinese_whatever_set_holds_it() {
    let every: BTreeSet<u32> = [0xB7, 0x4E00].into();
    let none = BTreeSet::new();
    for sets in [&every, &none] {
        assert_eq!(
            systems_of(&['\u{B7}'], sets, sets, sets),
            [SIMPLIFIED | TRADITIONAL]
        );
    }
}
