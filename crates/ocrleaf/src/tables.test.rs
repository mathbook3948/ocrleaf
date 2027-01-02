use super::*;

const HEIGHT: f32 = 20.0;

fn word(x0: f32, y: f32, text: &str) -> (FloatBox, &str) {
    let width = 10.0 * text.len() as f32;
    (
        FloatBox {
            x0,
            y0: y,
            x1: x0 + width,
            y1: y + HEIGHT,
        },
        text,
    )
}

fn placed<'a>(words: Vec<(FloatBox, &'a str)>) -> Placed<'a> {
    let bounds = words[1..]
        .iter()
        .fold(words[0].0, |acc, (bounds, _)| acc.union(bounds));
    Placed { bounds, words }
}

fn across(at: f32) -> Segment {
    Segment {
        horizontal: true,
        at,
        from: 0.0,
        to: 600.0,
        art: 0,
    }
}

fn down(at: f32, from: f32, to: f32) -> Segment {
    Segment {
        horizontal: false,
        at,
        from,
        to,
        art: 0,
    }
}

fn booktabs() -> Vec<Placed<'static>> {
    vec![
        placed(vec![word(10.0, -40.0, "Table"), word(70.0, -40.0, "1")]),
        placed(vec![word(10.0, 10.0, "Name")]),
        placed(vec![word(300.0, 10.0, "What")]),
        placed(vec![word(10.0, 60.0, "ATCG")]),
        placed(vec![word(300.0, 60.0, "gene"), word(350.0, 60.0, "id,")]),
        placed(vec![word(300.0, 85.0, "and"), word(340.0, 85.0, "length")]),
        placed(vec![word(10.0, 110.0, "ENc")]),
        placed(vec![word(300.0, 110.0, "ENc"), word(340.0, 110.0, "index")]),
    ]
}

#[test]
fn a_table_between_rules_keeps_wrapped_cells_in_their_row() {
    let rules = [across(0.0), across(40.0), across(140.0)];
    let found = find_tables(&booktabs(), &rules, HEIGHT);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lines, vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(
        found[0].rows,
        vec![
            vec!["Name", "What"],
            vec!["ATCG", "gene id, and length"],
            vec!["ENc", "ENc index"],
        ]
    );
}

#[test]
fn a_table_with_rules_across_the_lines_takes_its_columns_and_rows_from_them() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "a"), word(110.0, 10.0, "b")]),
        placed(vec![word(10.0, 60.0, "c")]),
        placed(vec![word(10.0, 85.0, "d"), word(110.0, 85.0, "e")]),
    ];
    let rules = [
        across(0.0),
        across(40.0),
        across(120.0),
        down(0.0, 0.0, 120.0),
        down(100.0, 0.0, 120.0),
        down(600.0, 0.0, 120.0),
    ];
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].rows, vec![vec!["a", "b"], vec!["c d", "e"]]);
}

#[test]
fn text_between_two_rules_without_columns_is_no_table() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "plain"), word(70.0, 10.0, "prose")]),
        placed(vec![word(10.0, 35.0, "goes"), word(60.0, 35.0, "on")]),
    ];
    assert!(find_tables(&lines, &[across(0.0), across(60.0)], HEIGHT).is_empty());
}

#[test]
fn a_single_rule_makes_no_table() {
    assert!(find_tables(&booktabs(), &[across(0.0)], HEIGHT).is_empty());
}

#[test]
fn rules_that_do_not_overlap_make_no_stack() {
    let left = Segment {
        to: 200.0,
        ..across(0.0)
    };
    let right = Segment {
        from: 400.0,
        art: 1,
        ..across(140.0)
    };
    assert!(find_tables(&booktabs(), &[left, right], HEIGHT).is_empty());
}

fn memo() -> Vec<Placed<'static>> {
    vec![
        placed(vec![word(10.0, 0.0, "Memo")]),
        placed(vec![word(10.0, 40.0, "To:")]),
        placed(vec![word(100.0, 40.0, "Site"), word(150.0, 40.0, "leads")]),
        placed(vec![word(10.0, 70.0, "From:")]),
        placed(vec![word(100.0, 70.0, "R.")]),
        placed(vec![word(10.0, 100.0, "Re:")]),
        placed(vec![word(100.0, 100.0, "racks")]),
        placed(vec![word(10.0, 140.0, "As"), word(40.0, 140.0, "agreed")]),
    ]
}

#[test]
fn cells_read_side_by_side_row_after_row_make_a_table_without_rules() {
    let found = find_tables(&memo(), &[], HEIGHT);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].lines, vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(
        found[0].rows,
        vec![
            vec!["To:", "Site leads"],
            vec!["From:", "R."],
            vec!["Re:", "racks"],
        ]
    );
}

#[test]
fn two_rows_side_by_side_are_too_few_for_a_table_without_rules() {
    let mut lines = memo();
    lines.drain(5..7);
    assert!(find_tables(&lines, &[], HEIGHT).is_empty());
}

#[test]
fn a_row_with_a_blank_first_cell_keeps_its_place() {
    let lines = vec![
        placed(vec![word(10.0, 0.0, "a")]),
        placed(vec![word(100.0, 0.0, "b")]),
        placed(vec![word(200.0, 0.0, "c")]),
        placed(vec![word(100.0, 30.0, "d")]),
        placed(vec![word(200.0, 30.0, "e")]),
        placed(vec![word(10.0, 60.0, "f")]),
        placed(vec![word(200.0, 60.0, "g")]),
    ];
    let found = find_tables(&lines, &[], HEIGHT);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].rows,
        vec![vec!["a", "b", "c"], vec!["", "d", "e"], vec!["f", "", "g"]]
    );
}

#[test]
fn two_text_columns_between_rules_read_column_by_column_are_no_table() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "left"), word(60.0, 10.0, "one")]),
        placed(vec![word(10.0, 35.0, "left"), word(60.0, 35.0, "two")]),
        placed(vec![word(10.0, 60.0, "left"), word(60.0, 60.0, "three")]),
        placed(vec![word(300.0, 10.0, "right"), word(360.0, 10.0, "one")]),
        placed(vec![word(300.0, 35.0, "right"), word(360.0, 35.0, "two")]),
        placed(vec![word(300.0, 60.0, "right"), word(360.0, 60.0, "three")]),
    ];
    assert!(find_tables(&lines, &[across(0.0), across(100.0)], HEIGHT).is_empty());
}

fn grid_rules(height: f32, columns: &[f32]) -> Vec<Segment> {
    let mut rules = vec![across(0.0), across(height)];
    rules.extend(columns.iter().map(|&at| down(at, 0.0, height)));
    rules
}

#[test]
fn a_cell_merged_over_rows_holds_its_text_in_its_first_row() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "kind"), word(210.0, 10.0, "name")]),
        placed(vec![word(210.0, 60.0, "a")]),
        placed(vec![word(10.0, 85.0, "two")]),
        placed(vec![word(10.0, 110.0, "lines")]),
        placed(vec![word(210.0, 135.0, "b")]),
        placed(vec![word(10.0, 180.0, "one"), word(210.0, 180.0, "c")]),
    ];
    let mut rules = grid_rules(220.0, &[0.0, 200.0, 600.0]);
    rules.extend([across(40.0), across(160.0)]);
    rules.push(Segment {
        from: 200.0,
        ..across(105.0)
    });
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].rows,
        vec![
            vec!["kind", "name"],
            vec!["two lines", "a"],
            vec!["", "b"],
            vec!["one", "c"],
        ]
    );
}

#[test]
fn a_cell_merged_between_ruled_ones_is_not_cut_by_the_rules_beside_it() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "a"), word(410.0, 10.0, "b")]),
        placed(vec![word(210.0, 30.0, "both")]),
        placed(vec![word(210.0, 55.0, "rows")]),
        placed(vec![word(10.0, 60.0, "c"), word(410.0, 60.0, "d")]),
    ];
    let mut rules = grid_rules(90.0, &[0.0, 200.0, 400.0, 600.0]);
    rules.push(Segment {
        to: 200.0,
        ..across(45.0)
    });
    rules.push(Segment {
        from: 400.0,
        ..across(45.0)
    });
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(
        found[0].rows,
        vec![vec!["a", "both rows", "b"], vec!["c", "", "d"]]
    );
}

#[test]
fn a_cell_merged_over_columns_holds_its_text_in_its_first_column() {
    let lines = vec![
        placed(vec![word(150.0, 10.0, "wide"), word(210.0, 10.0, "title")]),
        placed(vec![word(10.0, 60.0, "a"), word(210.0, 60.0, "b")]),
        placed(vec![word(10.0, 110.0, "c"), word(210.0, 110.0, "d")]),
    ];
    let mut rules = grid_rules(140.0, &[0.0, 600.0]);
    rules.extend([across(45.0), across(95.0), down(200.0, 45.0, 140.0)]);
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(
        found[0].rows,
        vec![vec!["wide title", ""], vec!["a", "b"], vec!["c", "d"]]
    );
}

#[test]
fn a_cell_that_merged_ones_bend_around_keeps_its_own_text() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "own"), word(210.0, 10.0, "b")]),
        placed(vec![word(10.0, 60.0, "c"), word(210.0, 60.0, "d")]),
        placed(vec![word(10.0, 110.0, "e"), word(210.0, 110.0, "f")]),
    ];
    let mut rules = grid_rules(140.0, &[0.0, 600.0]);
    rules.extend([down(200.0, 0.0, 45.0), down(200.0, 95.0, 140.0)]);
    rules.push(across(95.0));
    rules.push(Segment {
        to: 200.0,
        ..across(45.0)
    });
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(found[0].rows, vec![vec!["own", "b c d"], vec!["e", "f"]]);
}

#[test]
fn the_pieces_of_a_line_in_a_cell_read_from_left_to_right() {
    let lines = vec![
        placed(vec![word(10.0, 10.0, "a"), word(110.0, 10.0, "b")]),
        placed(vec![word(300.0, 59.0, "gap")]),
        placed(vec![word(10.0, 60.0, "c"), word(110.0, 60.0, "wide")]),
        placed(vec![word(110.0, 85.0, "below")]),
    ];
    let mut rules = grid_rules(120.0, &[0.0, 100.0, 600.0]);
    rules.push(across(40.0));
    let found = find_tables(&lines, &rules, HEIGHT);
    assert_eq!(
        found[0].rows,
        vec![vec!["a", "b"], vec!["c", "wide gap below"]]
    );
}
