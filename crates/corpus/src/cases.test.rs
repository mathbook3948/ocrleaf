use super::*;
use crate::image::GrayImage;
use crate::rect::Rect;
use crate::truth::BlockKind;
use crate::truth::TruthChar;
use crate::truth::TruthLine;

fn tiny_page() -> Page {
    Page {
        image: GrayImage::filled(60, 80, 255),
        truth: Truth {
            lines: vec![TruthLine {
                block: 0,
                kind: BlockKind::Paragraph,
                rect: Rect::new(5.0, 5.0, 50.0, 20.0),
                text: "x".to_string(),
            }],
            chars: vec![TruthChar {
                line: 0,
                index: 0,
                rect: Rect::new(6.0, 6.0, 20.0, 19.0),
                ch: 'x',
            }],
        },
    }
}

#[test]
fn every_page_meets_every_profile() {
    assert_eq!(cases().len(), PAGES.len() * PROFILES.len());
}

#[test]
fn names_are_unique() {
    let mut names: Vec<String> = cases().iter().map(EvalCase::name).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), PAGES.len() * PROFILES.len());
}

#[test]
fn building_twice_gives_the_same_page() {
    let clean = tiny_page();
    for case in cases() {
        assert_eq!(case.build(&clean), case.build(&clean));
    }
}

#[test]
fn clean_profile_changes_nothing() {
    let clean = tiny_page();
    let case = cases()
        .into_iter()
        .find(|case| case.profile.name == "clean")
        .unwrap();
    assert_eq!(case.build(&clean), clean);
}

#[test]
fn skew_follows_the_rotation_steps() {
    let skew = |name: &str| {
        cases()
            .into_iter()
            .find(|case| case.profile.name == name)
            .unwrap()
            .skew_degrees()
    };
    assert_eq!(skew("clean"), 0.0);
    assert_eq!(skew("scan"), 0.5);
    assert_eq!(skew("rot15"), 15.0);
    assert_eq!(skew("rot90"), -90.0);
}

#[test]
fn held_out_pages_are_marked_and_the_rest_are_tuning_pages() {
    assert!(HELD_OUT.iter().all(|page| PAGES.contains(page)));
    let held_out = cases().iter().filter(|case| case.is_held_out()).count();
    assert_eq!(held_out, HELD_OUT.len() * PROFILES.len());
    assert!(HELD_OUT.len() < PAGES.len());
}
