use super::*;

const HEIGHT: i32 = 32;

fn ink(kind: Kind, x0: i32, x1: i32) -> Ink {
    Ink { kind, x0, x1 }
}

fn cells(kind: Kind, count: usize, start: i32, pitch: i32, width: i32) -> Vec<Ink> {
    (0..count as i32)
        .map(|at| {
            let x0 = start + at * pitch + (pitch - width) / 2;
            ink(kind, x0, x0 + width)
        })
        .collect()
}

fn line(parts: &[Vec<Ink>]) -> Vec<Ink> {
    parts.concat()
}

#[test]
fn a_run_that_fills_its_cells_at_the_cell_pitch_is_settled() {
    let inks = line(&[
        cells(Kind::Ideographic, 3, 0, 32, 28),
        cells(Kind::AsciiLetter, 3, 96, 32, 20),
        cells(Kind::Ideographic, 2, 192, 32, 28),
    ]);
    let marks = settled(&inks, HEIGHT);
    assert_eq!(marks, [false, false, false, true, true, true, false, false]);
}

#[test]
fn a_run_of_both_forms_is_settled_whole() {
    let mut twins = cells(Kind::AsciiLetter, 4, 96, 32, 20);
    twins[1].kind = Kind::WideLetter;
    twins[3].kind = Kind::AsciiDigit;
    let inks = line(&[cells(Kind::Ideographic, 3, 0, 32, 28), twins]);
    let marks = settled(&inks, HEIGHT);
    assert_eq!(marks[3..], [true; 4]);
}

#[test]
fn a_run_with_one_step_off_the_cell_pitch_is_settled_in_none_of_its_glyphs() {
    let mut twins = cells(Kind::AsciiLetter, 6, 96, 32, 20);
    for ink in &mut twins[..3] {
        ink.x0 -= 6;
        ink.x1 -= 6;
    }
    let inks = line(&[cells(Kind::Ideographic, 3, 0, 32, 28), twins]);
    let marks = settled(&inks, HEIGHT);
    assert!(marks.iter().all(|&mark| !mark));
}

#[test]
fn a_run_on_a_pitch_of_nine_tenths_of_the_cell_is_not_settled() {
    let inks = line(&[
        cells(Kind::Hangul, 3, 0, 40, 36),
        cells(Kind::AsciiLetter, 3, 130, 36, 24),
        cells(Kind::Hangul, 3, 250, 40, 36),
    ]);
    assert!(settled(&inks, HEIGHT).iter().all(|&mark| !mark));
    let inks = line(&[
        cells(Kind::Hangul, 3, 0, 40, 36),
        cells(Kind::AsciiLetter, 3, 130, 40, 24),
        cells(Kind::Hangul, 3, 250, 40, 36),
    ]);
    assert_eq!(settled(&inks, HEIGHT)[3..6], [true; 3]);
}

#[test]
fn letters_with_narrow_ink_on_the_cell_pitch_are_not_settled() {
    for (width, expected) in [(14, false), (18, true)] {
        let inks = line(&[
            cells(Kind::Ideographic, 3, 0, 32, 28),
            cells(Kind::AsciiLetter, 3, 96, 32, width),
        ]);
        assert_eq!(settled(&inks, HEIGHT)[3..], [expected; 3], "width {width}");
    }
}

#[test]
fn a_line_with_no_ideograph_has_no_grid_to_stand_on() {
    let letters = cells(Kind::AsciiLetter, 3, 0, 32, 20);
    assert_eq!(settled(&letters, HEIGHT), [false; 3]);
    let digits = cells(Kind::AsciiDigit, 3, 0, 32, 20);
    assert_eq!(settled(&digits, HEIGHT), [false; 3]);
}

#[test]
fn a_run_of_three_needs_only_one_ideograph_on_its_line() {
    let inks = line(&[
        cells(Kind::AsciiLetter, 3, 0, 32, 20),
        cells(Kind::Ideographic, 1, 96, 32, 28),
    ]);
    assert_eq!(settled(&inks, HEIGHT)[..3], [true; 3]);
}

#[test]
fn a_run_of_two_needs_an_ideograph_on_the_cell_pitch_beside_it() {
    let alone = cells(Kind::AsciiDigit, 2, 0, 32, 20);
    assert_eq!(settled(&alone, HEIGHT), [false; 2]);
    let beside = line(&[
        cells(Kind::AsciiDigit, 2, 0, 32, 20),
        cells(Kind::Ideographic, 2, 64, 32, 28),
    ]);
    assert_eq!(settled(&beside, HEIGHT)[..2], [true; 2]);
    let away = line(&[
        cells(Kind::AsciiDigit, 2, 0, 32, 20),
        cells(Kind::Ideographic, 2, 88, 32, 28),
    ]);
    assert_eq!(settled(&away, HEIGHT)[..2], [false; 2]);
}

#[test]
fn a_single_letter_is_never_settled() {
    let inks = line(&[
        cells(Kind::Ideographic, 3, 0, 32, 28),
        cells(Kind::WideLetter, 1, 96, 32, 20),
        cells(Kind::Ideographic, 3, 128, 32, 28),
    ]);
    assert!(!settled(&inks, HEIGHT)[3]);
}

#[test]
fn two_runs_of_a_line_are_decided_one_by_one() {
    let inks = line(&[
        cells(Kind::Ideographic, 3, 0, 32, 28),
        cells(Kind::AsciiLetter, 3, 96, 32, 20),
        cells(Kind::Ideographic, 1, 192, 32, 28),
        cells(Kind::AsciiDigit, 3, 240, 40, 20),
    ]);
    let marks = settled(&inks, HEIGHT);
    assert_eq!(marks[3..6], [true; 3]);
    assert_eq!(marks[7..], [false; 3]);
}

#[test]
fn the_cell_pitch_is_the_pitch_of_the_syllables_and_ideographs_beside_the_run() {
    let pitch = Grid::of(
        &line(&[
            cells(Kind::Hangul, 2, 0, 40, 36),
            cells(Kind::Ideographic, 1, 80, 40, 36),
        ]),
        HEIGHT,
    );
    assert_eq!(pitch.map(|grid| grid.reference), Some(80));
    let few = Grid::of(&cells(Kind::Hangul, 2, 0, 40, 36), HEIGHT);
    assert_eq!(few.map(|grid| grid.reference), Some(2 * HEIGHT));
    let none = Grid::of(&cells(Kind::AsciiDigit, 3, 0, 40, 36), HEIGHT);
    assert!(none.is_none());
}
