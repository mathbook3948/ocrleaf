use super::*;
use crate::testkit::component;
use crate::testkit::scale_300;
use crate::work;

fn word(x: u32, y: u32, glyphs: u32) -> Vec<Component> {
    (0..glyphs)
        .map(|index| component(x + index * 46, y, x + index * 46 + 40, y + 44))
        .collect()
}

fn build(parts: &[Component], rules: &[Rule]) -> Vec<Line> {
    build_lines(
        parts,
        &[],
        rules,
        Frame::new(0),
        scale_300(2480, 3508),
        Bands::Join,
    )
}

fn horizontal_extent(lines: &[Line]) -> Vec<(u32, u32)> {
    lines
        .iter()
        .map(|l| (l.bounds.x0.round() as u32, l.bounds.x1.round() as u32))
        .collect()
}

#[test]
fn glyphs_and_a_word_space_make_one_line() {
    let mut parts = word(240, 400, 6);
    parts.extend(word(240 + 6 * 46 + 22, 400, 5));
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 1);
    assert_eq!(
        horizontal_extent(&lines),
        vec![(240, 240 + 11 * 46 + 22 - 6)]
    );
}

#[test]
fn pieces_of_one_syllable_stay_together() {
    let mut parts = vec![
        component(300, 400, 330, 420),
        component(300, 425, 330, 444),
        component(334, 400, 340, 444),
    ];
    parts.extend(word(380, 400, 4));
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 1);
}

#[test]
fn lines_stack_without_merging() {
    let mut parts = Vec::new();
    for row in 0..5 {
        parts.extend(word(240, 400 + row * 70, 12));
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 5);
    assert!(
        lines
            .windows(2)
            .all(|pair| pair[0].bounds.y0 < pair[1].bounds.y0)
    );
}

#[test]
fn a_wide_gap_splits_a_line_and_the_left_column_reads_first() {
    let mut parts = Vec::new();
    for row in 0..4 {
        parts.extend(word(240, 400 + row * 70, 20));
        parts.extend(word(1300, 400 + row * 70, 20));
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 8);
    let lefts: Vec<u32> = lines.iter().map(|l| l.bounds.x0.round() as u32).collect();
    assert_eq!(lefts, vec![240, 240, 240, 240, 1300, 1300, 1300, 1300]);
}

#[test]
fn a_vertical_rule_splits_a_line_that_the_gap_alone_would_join() {
    let mut parts = word(240, 400, 4);
    parts.extend(word(240 + 4 * 46 + 30, 400, 4));
    let joined = build(&parts, &[]);
    assert_eq!(joined.len(), 1);
    let rule = Rule {
        horizontal: false,
        position: 240 + 4 * 46 + 12,
        start: 380,
        end: 460,
        art: 0,
    };
    assert_eq!(build(&parts, &[rule]).len(), 2);
    let elsewhere = Rule {
        start: 600,
        end: 700,
        ..rule
    };
    assert_eq!(build(&parts, &[elsewhere]).len(), 1);
}

#[test]
fn a_table_reads_row_by_row_because_rules_cross_its_column_gaps() {
    let mut parts = Vec::new();
    for row in 0..3 {
        for column in 0..3 {
            parts.extend(word(250 + column * 700, 420 + row * 90, 3));
        }
    }
    let rules: Vec<Rule> = (0..4)
        .map(|row| Rule {
            horizontal: true,
            position: 400 + row * 90,
            start: 235,
            end: 2300,
            art: 0,
        })
        .collect();
    let lines = build(&parts, &rules);
    assert_eq!(lines.len(), 9);
    let order: Vec<(u32, u32)> = lines
        .iter()
        .map(|l| {
            (
                l.bounds.y0.round() as u32 / 90,
                l.bounds.x0.round() as u32 / 700,
            )
        })
        .collect();
    let expected: Vec<(u32, u32)> = (0..3)
        .flat_map(|row| (0..3).map(move |column| (row + 4, column)))
        .collect();
    assert_eq!(order, expected);
}

#[test]
fn a_title_reads_before_two_columns() {
    let mut parts = word(240, 240, 12);
    for row in 0..6 {
        parts.extend(word(240, 400 + row * 70, 20));
        parts.extend(word(1300, 400 + row * 70, 20));
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 13);
    assert!(lines[0].bounds.y1 < 300.0);
    assert!(lines[1..7].iter().all(|l| l.bounds.x0 < 300.0));
    assert!(lines[7..].iter().all(|l| l.bounds.x0 > 1200.0));
}

fn columns_below(heading: Vec<Component>, rows: u32) -> Vec<Component> {
    let mut parts = heading;
    for row in 0..rows {
        parts.extend(word(240, 500 + row * 70, 20));
        parts.extend(word(1300, 500 + row * 70, 20));
    }
    parts
}

#[test]
fn a_heading_across_both_columns_still_leaves_the_columns_whole() {
    let lines = build(&columns_below(word(240, 300, 40), 6), &[]);
    assert_eq!(lines.len(), 13);
    assert!(lines[0].bounds.y1 < 400.0);
    assert!(lines[1..7].iter().all(|l| l.bounds.x0 < 300.0));
    assert!(lines[7..].iter().all(|l| l.bounds.x0 > 1200.0));
}

#[test]
fn a_rule_that_only_touches_the_edge_of_a_column_does_not_join_the_columns() {
    let touching = Rule {
        horizontal: true,
        position: 700,
        start: 1298,
        end: 2200,
        art: 0,
    };
    let lines = build(&columns_below(word(240, 300, 20), 6), &[touching]);
    assert!(lines[1..7].iter().all(|l| l.bounds.x0 < 300.0));
    let across = Rule {
        start: 235,
        ..touching
    };
    let lines = build(&columns_below(word(240, 300, 20), 6), &[across]);
    assert!(lines[1..7].iter().any(|l| l.bounds.x0 > 1200.0));
}

#[test]
fn a_table_without_rules_reads_row_by_row_because_its_cells_are_far_apart() {
    let mut parts = Vec::new();
    for row in 0..4 {
        for column in 0..3 {
            parts.extend(word(250 + column * 700, 420 + row * 90, 3));
        }
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 12);
    assert!(lines.windows(2).all(
        |pair| (pair[0].bounds.y0, pair[0].bounds.x0) < (pair[1].bounds.y0, pair[1].bounds.x0)
    ));
}

#[test]
fn the_parts_of_a_lone_glyph_and_its_stop_form_one_line() {
    let parts = vec![
        component(241, 890, 248, 897),
        component(250, 890, 277, 908),
        component(238, 902, 246, 908),
        component(239, 914, 248, 928),
        component(252, 914, 274, 929),
        component(282, 915, 295, 928),
    ];
    let mut text = parts.clone();
    for row in 1..8 {
        text.extend(word(240, 890 + row * 70, 20));
    }
    let lines = build(&text, &[]);
    let first = lines
        .iter()
        .find(|l| l.bounds.y0 < 900.0)
        .expect("the lone glyph is a line");
    assert!(first.bounds.y1 > 925.0);
    assert!(first.bounds.x1 > 290.0);
}

#[test]
fn bounds_are_scaled_back_to_input_pixels() {
    let scale = Scale {
        input_width: 1240,
        input_height: 1754,
        ..scale_300(2480, 3508)
    };
    let parts = word(240, 400, 6);
    let lines = build_lines(&parts, &[], &[], Frame::new(0), scale, Bands::Join);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].bounds.x0.round(), 120.0);
    assert_eq!(lines[0].bounds.y0.round(), 200.0);
    assert_eq!(lines[0].frame_box.x0.round(), 240.0);
}

#[test]
fn a_tilted_line_is_boxed_by_its_turned_back_corners() {
    let degrees = 10.0f64;
    let (sin, cos) = (degrees.to_radians().sin(), degrees.to_radians().cos());
    let parts: Vec<Component> = (0..12)
        .map(|index| {
            let (x, y) = (500.0 + f64::from(index) * 46.0 + 20.0, 600.0 + 22.0);
            let (rx, ry) = (x * cos - y * sin + 400.0, x * sin + y * cos);
            let half = (20.0 * (cos + sin), 22.0 * (cos + sin));
            component(
                (rx - half.0) as u32,
                (ry - half.1) as u32,
                (rx + half.0) as u32,
                (ry + half.1) as u32,
            )
        })
        .collect();
    let lines = build_lines(
        &parts,
        &[],
        &[],
        Frame::new(10_000),
        scale_300(2480, 3508),
        Bands::Join,
    );
    assert_eq!(lines.len(), 1);
    let line = lines[0];
    assert!((line.frame_box.height() - 44.0).abs() < 8.0);
    assert!(line.bounds.y1 - line.bounds.y0 > 100.0);
}

#[test]
fn no_components_no_lines() {
    assert!(build(&[], &[]).is_empty());
}

fn staircase(levels: u32) -> Vec<Component> {
    let step = 376;
    let mut parts = Vec::new();
    for level in 0..levels {
        let (x, y) = (240 + level * step, 400 + level * 100);
        for row in 0..4 {
            parts.extend(word(x, y + row * 70, 6));
        }
        parts.extend(word(x + step, y, 40));
    }
    parts
}

fn work_of_build(parts: &[Component]) -> (u64, usize) {
    work::take();
    let lines = build(parts, &[]);
    (work::take(), lines.len())
}

#[test]
fn a_staircase_that_peels_one_block_per_cut_costs_linear_work() {
    let (small, small_lines) = work_of_build(&staircase(128));
    let (large, large_lines) = work_of_build(&staircase(512));
    println!(
        "staircase N {small} 4N {large} ratio {:.2}",
        large as f64 / small as f64
    );
    assert_eq!(small_lines, 128 * 5);
    assert_eq!(large_lines, 512 * 5);
    assert!(large <= 5 * small + 10_000, "{large} against {small}");
}

fn bar(x: u32, y: u32) -> Component {
    Component {
        pixels: 6 * 40,
        edges: 2 * (6 + 40),
        ..component(x, y, x + 6, y + 40)
    }
}

fn wire(x: u32, y: u32) -> Component {
    Component {
        pixels: 3 * 90,
        edges: 2 * (3 + 90),
        ..component(x, y, x + 3, y + 90)
    }
}

fn build_among(parts: &[Component], drawing: &[Component]) -> Vec<Line> {
    build_lines(
        parts,
        drawing,
        &[],
        Frame::new(0),
        scale_300(2480, 3508),
        Bands::Join,
    )
}

#[test]
fn a_lone_bar_is_a_line() {
    assert_eq!(build(&[bar(100, 100)], &[]).len(), 1);
}

fn solid(x0: u32, y0: u32, x1: u32, y1: u32) -> Component {
    Component {
        pixels: (x1 - x0) * (y1 - y0),
        edges: 2 * (x1 - x0 + y1 - y0),
        ..component(x0, y0, x1, y1)
    }
}

#[test]
fn bars_on_a_common_baseline_are_not_lines_and_two_are() {
    let baseline = 500;
    let heights = [40, 62, 33, 71];
    let bars: Vec<Component> = heights
        .iter()
        .enumerate()
        .map(|(at, height)| {
            let left = 300 + 220 * at as u32;
            solid(left, baseline - height, left + 7, baseline)
        })
        .collect();
    let mut parts = word(300, 800, 8);
    parts.extend(bars.iter().copied());
    assert_eq!(build(&parts, &[]).len(), 1);
    let mut pair = word(300, 800, 8);
    pair.extend(bars[..2].iter().copied());
    assert_eq!(build(&pair, &[]).len(), 3);
}

#[test]
fn bars_from_a_common_left_edge_are_not_lines() {
    let bars: Vec<Component> = [120, 260, 90, 190]
        .iter()
        .enumerate()
        .map(|(at, length)| {
            let top = 300 + 90 * at as u32;
            solid(400, top, 400 + length, top + 30)
        })
        .collect();
    let mut parts = word(300, 800, 8);
    parts.extend(bars.iter().copied());
    assert_eq!(build(&parts, &[]).len(), 1);
}

#[test]
fn pieces_of_one_axis_stacked_between_bars_are_not_lines() {
    let pieces: Vec<Component> = [(100, 140), (190, 215), (260, 310), (360, 380)]
        .iter()
        .map(|&(top, bottom)| solid(400, top, 403, bottom))
        .collect();
    let mut parts = word(300, 800, 8);
    parts.extend(pieces.iter().copied());
    assert_eq!(build(&parts, &[]).len(), 1);
    let mut two = word(300, 800, 8);
    two.extend(pieces[..2].iter().copied());
    assert_eq!(build(&two, &[]).len(), 3);
}

#[test]
fn solid_strokes_of_unlike_widths_and_baselines_stay_lines() {
    let strokes = [
        solid(300, 460, 307, 500),
        solid(560, 440, 580, 485),
        solid(900, 470, 903, 520),
    ];
    let mut parts = word(300, 800, 8);
    parts.extend(strokes);
    assert_eq!(build(&parts, &[]).len(), 4);
}

#[test]
fn a_bar_among_wires_and_no_letters_is_not_a_line() {
    let wires: Vec<Component> = (0..4).map(|k| wire(140 + 40 * k, 100)).collect();
    assert!(build_among(&[bar(100, 100)], &wires).is_empty());
    assert_eq!(build_among(&[bar(100, 100)], &wires[..1]).len(), 1);
}

#[test]
fn letters_beside_a_bar_outweigh_the_wires_around_it() {
    let wires: Vec<Component> = (0..3).map(|k| wire(900 + 40 * k, 100)).collect();
    let mut parts = word(300, 100, 4);
    parts.push(bar(300 + 4 * 46 + 6, 100));
    let lines = build_among(&parts, &wires);
    assert_eq!(lines.len(), 1);
}

#[test]
fn a_solid_mark_is_not_a_line_and_a_bar_with_a_dot_is() {
    let square = Component {
        pixels: 40 * 40,
        edges: 4 * 40,
        ..component(100, 100, 140, 140)
    };
    assert!(build(&[square], &[]).is_empty());
    let dot = Component {
        pixels: 6 * 6,
        edges: 4 * 6,
        ..component(100, 90, 106, 96)
    };
    assert!(build(&[bar(100, 100), dot], &[]).is_empty());
}

#[test]
fn a_row_of_flat_dashes_is_not_a_line() {
    let dashes: Vec<Component> = (0..20)
        .map(|index| {
            let x = 100 + index * 28;
            Component {
                pixels: 14 * 2,
                edges: 2 * (14 + 2),
                ..component(x, 300, x + 14, 302)
            }
        })
        .collect();
    assert!(build(&dashes, &[]).is_empty());
}

#[test]
fn a_row_of_small_solid_pieces_is_not_a_line() {
    let specks: Vec<Component> = (0..30)
        .map(|index| {
            let x = 100 + index * 14;
            let y = 300 + (index % 3) * 8;
            Component {
                pixels: 12 * 12,
                edges: 2 * (12 + 12),
                ..component(x, y, x + 12, y + 12)
            }
        })
        .collect();
    assert!(build(&specks, &[]).is_empty());
}

fn speck(x: u32, y: u32) -> Component {
    Component {
        x0: x,
        y0: y,
        x1: x + 5,
        y1: y + 8,
        pixels: 14,
        edges: 34,
    }
}

#[test]
fn a_strip_of_specks_beside_text_is_not_a_line() {
    let mut parts = Vec::new();
    for row in 0..5 {
        parts.extend(word(240, 400 + row * 70, 12));
    }
    for step in 0..40 {
        for offset in 0..3 {
            parts.push(speck(50 + offset * 4, 380 + step * 9));
        }
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 5);
    assert!(lines.iter().all(|line| line.bounds.x0 >= 240.0));
}

fn syllable_with_a_final(x: u32, y: u32) -> Vec<Component> {
    vec![
        component(x, y, x + 24, y + 24),
        component(x + 28, y, x + 34, y + 24),
        component(x + 4, y + 30, x + 34, y + 44),
    ]
}

#[test]
fn a_short_line_whose_syllables_all_carry_a_final_stays_one_line() {
    let mut parts = Vec::new();
    for row in 0..3 {
        parts.extend(word(240, 300 + row * 70, 12));
    }
    parts.extend(syllable_with_a_final(240, 600));
    parts.extend(syllable_with_a_final(286, 600));
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 4);
    let last = lines[3].bounds;
    assert_eq!((last.y0.round(), last.y1.round()), (600.0, 644.0));
}

#[test]
fn the_halves_of_a_line_stay_apart_while_an_orientation_is_judged() {
    let mut parts = Vec::new();
    for row in 0..3 {
        parts.extend(word(240, 300 + row * 70, 12));
    }
    parts.extend(syllable_with_a_final(240, 600));
    parts.extend(syllable_with_a_final(286, 600));
    let lines = build_lines(
        &parts,
        &[],
        &[],
        Frame::new(0),
        scale_300(2480, 3508),
        Bands::Apart,
    );
    let last = lines[3].bounds;
    assert_eq!((last.y0.round(), last.y1.round()), (600.0, 624.0));
}

#[test]
fn a_speck_under_the_upper_halves_of_a_line_does_not_join_it() {
    let mut parts = Vec::new();
    for row in 0..3 {
        parts.extend(word(240, 300 + row * 70, 12));
    }
    for x in [240, 286] {
        parts.push(component(x, 600, x + 24, 624));
        parts.push(component(x + 28, 600, x + 34, 624));
    }
    parts.push(component(250, 630, 253, 633));
    let lines = build(&parts, &[]);
    let last = lines[3].bounds;
    assert_eq!((last.y0.round(), last.y1.round()), (600.0, 624.0));
}

#[test]
fn two_lines_of_small_print_stay_two_lines() {
    let mut parts = Vec::new();
    for row in 0..3 {
        parts.extend(word(240, 300 + row * 70, 12));
    }
    for row in 0..2 {
        parts.extend((0..12).map(|index| {
            component(
                240 + index * 30,
                600 + row * 34,
                266 + index * 30,
                628 + row * 34,
            )
        }));
    }
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 5);
}

#[test]
fn an_underscore_under_the_baseline_joins_the_name_it_stands_in() {
    let mut parts = word(240, 400, 3);
    parts.push(component(374, 448, 400, 451));
    parts.extend(word(404, 400, 3));
    let lines = build(&parts, &[]);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].frame_box.y1, 451.0);
}

#[test]
fn an_underline_under_a_letter_does_not_join_its_line() {
    let mut parts = word(240, 400, 3);
    parts.extend(word(404, 400, 3));
    parts.push(component(402, 448, 446, 451));
    let lines = build(&parts, &[]);
    assert_eq!(lines[0].frame_box.y1, 444.0);
}

#[test]
fn finals_that_reach_into_the_tall_syllables_above_them_stay_in_their_line() {
    let word = |x: u32, y: u32| {
        vec![
            component(x, y, x + 33, y + 14),
            component(x - 3, y + 20, x + 36, y + 33),
            component(x + 40, y, x + 77, y + 30),
            component(x, y + 30, x + 34, y + 41),
            component(x + 44, y + 31, x + 77, y + 41),
        ]
    };
    let mut parts = word(403, 223);
    parts.extend((0..6).map(|at| component(700 + at * 42, 223, 736 + at * 42, 264)));
    let lines = build(&parts, &[]);
    let first = lines.iter().find(|line| line.bounds.x0 < 500.0).unwrap();
    assert_eq!((first.bounds.y0, first.bounds.y1), (223.0, 264.0));
    assert_eq!(lines.iter().filter(|l| l.bounds.x0 < 500.0).count(), 1);
}

#[test]
fn two_lines_of_a_cell_set_solid_stay_two_lines() {
    let mut parts = Vec::new();
    for row in 0..2 {
        parts.extend((0..3).map(|at| {
            let (x, y) = (403 + at * 42, 223 + row * 43);
            component(x, y, x + 36, y + 41)
        }));
    }
    assert_eq!(build(&parts, &[]).len(), 2);
}
