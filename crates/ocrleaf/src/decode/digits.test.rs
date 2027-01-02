use super::*;
use crate::lattice::Edge;
use crate::recognizer::Candidate;
use crate::recognizer::OUTPUT;
use crate::recognizer::Ranked;
use crate::recognizer::Recognition;
use crate::recognizer::SHORTLIST;
use crate::recognizer::Style;

const CHARS: &str = "0123456789AO_";
const HEIGHT: i32 = 100;

fn ink(width: i32) -> InkBox {
    InkBox {
        x0: 0,
        y0: 0,
        x1: width,
        y1: HEIGHT,
    }
}

fn class_of(c: char) -> u32 {
    CHARS.find(c).unwrap() as u32
}

fn read(text: &[(char, i32)], known: &DigitWidths) -> (DigitWidths, bool) {
    let kinds: Vec<Kind> = CHARS.chars().map(crate::script::kind_of).collect();
    let mut reading = Reading::default();
    let mut scored = Vec::new();
    for (at, &(c, width)) in text.iter().enumerate() {
        let edge = Edge {
            from: at as u32,
            to: at as u32 + 1,
            x0: 0,
            x1: width,
            y0: 0,
            y1: HEIGHT,
            gap_squared: 0,
        };
        reading.chars.push((class_of(c), edge));
        reading.scored_at.push(at as u32);
        scored.push(Scored {
            edge,
            recognition: Some(Recognition {
                shortlist: [Candidate::default(); SHORTLIST],
                len: 0,
                ink: ink(width),
                style: Style::Merged,
            }),
            ranked: Ranked {
                items: [Candidate::default(); OUTPUT],
                len: 0,
                farther_dash: 0,
            },
        });
    }
    let digits: [u32; DIGITS] = std::array::from_fn(|value| value as u32);
    let classes = (&digits, class_of('_'));
    digit_widths(&reading, &scored, &kinds, classes, known)
}

#[test]
fn a_digit_wider_than_any_the_page_draws_costs_by_the_square_of_the_difference() {
    let (shown, _) = read(&[('2', 52), ('0', 50), ('0', 54)], &DigitWidths::default());
    assert!(shown.any());
    assert_eq!(shown.cost(0, ink(54)), 0);
    assert_eq!(shown.cost(0, ink(30)), 0);
    assert_eq!(shown.cost(0, ink(64)) * 4, shown.cost(0, ink(74)));
    assert!(shown.cost(0, ink(64)) > 0);
    assert_eq!(shown.cost(7, ink(90)), 0);
    assert_eq!(shown.cost(10, ink(90)), 0);
}

#[test]
fn only_a_number_of_two_values_away_from_letters_shows_widths() {
    let none = DigitWidths::default();
    for text in [
        &[('0', 70), ('0', 70)][..],
        &[('7', 50)],
        &[('A', 70), ('1', 20), ('0', 70)],
        &[('1', 20), ('0', 70), ('_', 50)],
    ] {
        assert!(!read(text, &none).0.any(), "{text:?}");
    }
    let mut page = none;
    page.add(&read(&[('1', 20), ('0', 50)], &none).0);
    page.add(&read(&[('2', 50), ('0', 60)], &none).0);
    assert_eq!(page.widest[0], Some(600));
    let once = page;
    page.add(&once);
    assert_eq!(page, once);
}

#[test]
fn a_digit_of_a_name_is_doubtful_until_the_page_has_shown_that_digit() {
    let none = DigitWidths::default();
    assert!(read(&[('A', 70), ('0', 70)], &none).1);
    assert!(read(&[('0', 70), ('_', 50)], &none).1);
    assert!(!read(&[('2', 50), ('0', 50)], &none).1);
    let (shown, _) = read(&[('2', 50), ('0', 50)], &none);
    assert!(!read(&[('A', 70), ('0', 70)], &shown).1);
    assert!(read(&[('A', 70), ('1', 20)], &shown).1);
}
