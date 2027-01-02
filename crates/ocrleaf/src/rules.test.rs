use super::*;
use crate::components;
use crate::testkit::bits_from;
use crate::testkit::component;
use crate::testkit::scale_300;

fn sized(width: u32, height: u32, pixels: u32) -> Component {
    Component {
        x0: 10,
        y0: 10,
        x1: 10 + width,
        y1: 10 + height,
        pixels,
        edges: 4 * (width + height),
    }
}

#[test]
fn splits_specks_text_and_line_art() {
    let scale = scale_300(2480, 3508);
    let parts = [
        sized(1, 1, 1),
        sized(30, 40, 500),
        sized(300, 3, 900),
        sized(4, 200, 800),
        sized(600, 400, 4000),
        sized(500, 500, 200_000),
        sized(70, 8, 400),
    ];
    let split = split(&parts, scale);
    assert_eq!(split.text, vec![parts[1], parts[6]]);
    assert_eq!(split.line_art, vec![parts[2], parts[3], parts[4]]);
}

#[test]
fn the_size_limits_follow_the_resolution() {
    let low = Scale {
        dpi: 200,
        ..scale_300(1000, 1000)
    };
    let part = sized(66, 4, 130);
    assert_eq!(split(&[part], low).line_art.len(), 0);
    let part = sized(67, 4, 130);
    assert_eq!(split(&[part], low).line_art.len(), 1);
}

fn grid(x: usize, y: usize) -> bool {
    let horizontal = [100usize, 200, 300]
        .iter()
        .any(|&row| (row..row + 3).contains(&y))
        && (50..450).contains(&x);
    let vertical = [50usize, 250, 450]
        .iter()
        .any(|&col| (col..col + 3).contains(&x))
        && (100..303).contains(&y);
    let glyph = (80..110).contains(&x) && (130..170).contains(&y) && !(x + y).is_multiple_of(3);
    horizontal || vertical || glyph
}

#[test]
fn finds_the_rules_of_a_grid_and_ignores_the_text_inside() {
    let bits = bits_from(520, 380, grid);
    let all = components::extract(&bits, 0, 1000);
    let scale = scale_300(520, 380);
    let split = split(&all, scale);
    assert_eq!(split.line_art.len(), 1);
    assert!(!split.text.is_empty());
    let mut rules = find_rules(&bits, &split.text, &split.line_art, Frame::new(0), scale);
    rules.sort_by_key(|r| (r.horizontal, r.position));
    let vertical: Vec<i32> = rules
        .iter()
        .filter(|r| !r.horizontal)
        .map(|r| r.position)
        .collect();
    let horizontal: Vec<i32> = rules
        .iter()
        .filter(|r| r.horizontal)
        .map(|r| r.position)
        .collect();
    assert_eq!(vertical, vec![51, 251, 451]);
    assert_eq!(horizontal, vec![101, 201, 301]);
    let top = rules
        .iter()
        .find(|r| r.horizontal && r.position == 101)
        .unwrap();
    assert_eq!((top.start, top.end), (50, 452));
    let left = rules
        .iter()
        .find(|r| !r.horizontal && r.position == 51)
        .unwrap();
    assert_eq!((left.start, left.end), (100, 302));
}

#[test]
fn finds_a_rule_in_a_tilted_frame() {
    let slope = |x: usize| (x * 87 / 1000) as isize;
    let bits = bits_from(600, 200, |x, y| {
        let line = y as isize - slope(x);
        (50..53).contains(&line) && x > 20 && x < 560
    });
    let all = components::extract(&bits, 0, 1000);
    let scale = scale_300(600, 200);
    let split = split(&all, scale);
    assert_eq!(split.line_art.len(), 1);
    let frame = Frame::new(5_000);
    let rules = find_rules(&bits, &split.text, &split.line_art, frame, scale);
    let horizontal: Vec<&Rule> = rules.iter().filter(|r| r.horizontal).collect();
    assert_eq!(horizontal.len(), 1);
    assert!(horizontal[0].end - horizontal[0].start > 500);
}

#[test]
fn text_only_pages_have_no_rules() {
    let bits = bits_from(200, 100, |x, y| {
        (20..60).contains(&x) && (20..60).contains(&y)
    });
    let all = components::extract(&bits, 0, 100);
    let scale = scale_300(200, 100);
    let split = split(&all, scale);
    assert!(find_rules(&bits, &split.text, &split.line_art, Frame::new(0), scale).is_empty());
    assert_eq!(component(0, 0, 1, 1).width(), 1);
}

#[test]
fn a_long_wavy_hairline_is_dropped_and_not_counted_as_a_rule() {
    let scale = scale_300(2480, 3508);
    let hairline = Component {
        x0: 10,
        y0: 10,
        x1: 130,
        y1: 120,
        pixels: 400,
        edges: 552,
    };
    let split = split(&[hairline], scale);
    assert!(split.text.is_empty());
    assert!(split.line_art.is_empty());
    assert_eq!(split.drawing, vec![hairline]);
}

#[test]
fn halftone_dust_is_not_text() {
    let scale = scale_300(2480, 3508);
    let dust = Component {
        x0: 10,
        y0: 10,
        x1: 40,
        y1: 40,
        pixels: 60,
        edges: 400,
    };
    let split = split(&[dust], scale);
    assert!(split.text.is_empty());
    assert!(split.drawing.is_empty());
}

#[test]
fn a_speck_is_neither_text_nor_drawing() {
    let scale = scale_300(2480, 3508);
    let speck = sized(2, 2, 3);
    let split = split(&[speck], scale);
    assert_eq!(split, Split::default());
}

#[test]
fn a_box_around_a_word_is_line_art_and_not_a_glyph() {
    let scale = scale_300(2480, 3508);
    let frame = sized(285, 49, 1968);
    let split = split(&[frame], scale);
    assert_eq!(split.line_art, vec![frame]);
    assert!(split.text.is_empty());
}

fn rows_of(gap: std::ops::Range<usize>) -> Vec<(i32, i32)> {
    let bits = bits_from(700, 300, |x, y| {
        let row = |at: usize| (at..at + 3).contains(&y) && (50..650).contains(&x);
        let side = (50..53).contains(&x) || (647..650).contains(&x);
        row(50) || row(250) || (row(150) && !gap.contains(&x)) || (side && (50..253).contains(&y))
    });
    let all = components::extract(&bits, 0, 1000);
    let scale = scale_300(700, 300);
    let split = split(&all, scale);
    find_rules(&bits, &split.text, &split.line_art, Frame::new(0), scale)
        .iter()
        .filter(|rule| rule.horizontal && rule.position == 151)
        .map(|rule| (rule.start, rule.end))
        .collect()
}

#[test]
fn a_merged_cell_parts_a_rule_and_a_break_of_a_scan_does_not() {
    assert_eq!(rows_of(250..450), vec![(50, 249), (450, 649)]);
    assert_eq!(rows_of(300..330), vec![(50, 649)]);
}
