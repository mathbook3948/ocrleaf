use super::*;

fn line(text: &str) -> Line {
    Line {
        text: text.to_string(),
        bounds: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 1.0,
            y1: 1.0,
        },
        words: Vec::new(),
    }
}

fn text_of(lines: Vec<Line>) -> Text {
    Text {
        lines,
        rules: Vec::new(),
        tables: Vec::new(),
        rotation: 0,
        skew: 0.0,
    }
}

#[test]
fn plain_text_has_one_row_per_line_and_no_trailing_newline() {
    assert_eq!(text_of(Vec::new()).to_plain_string(), "");
    assert_eq!(text_of(vec![line("a b")]).to_plain_string(), "a b");
    assert_eq!(
        text_of(vec![line("one"), line("two"), line("three")]).to_plain_string(),
        "one\ntwo\nthree"
    );
}

#[test]
fn a_rule_is_horizontal_when_it_runs_along_x() {
    let rule = |x0, y0, x1, y1| Rule { x0, y0, x1, y1 };
    assert!(rule(0.0, 5.0, 100.0, 5.0).is_horizontal());
    assert!(rule(100.0, 5.0, 0.0, 6.0).is_horizontal());
    assert!(!rule(5.0, 0.0, 5.0, 100.0).is_horizontal());
    assert!(!rule(5.0, 100.0, 7.0, 0.0).is_horizontal());
}

#[test]
fn a_box_converts_edge_for_edge() {
    let bounds = FloatBox {
        x0: 1.5,
        y0: 2.5,
        x1: 3.5,
        y1: 4.5,
    };
    let rect = Rect::from(bounds);
    assert_eq!((rect.x0, rect.y0, rect.x1, rect.y1), (1.5, 2.5, 3.5, 4.5));
}

fn table(lines: Vec<usize>, rows: &[&[&str]]) -> Table {
    Table {
        bounds: Rect {
            x0: 0.0,
            y0: 0.0,
            x1: 1.0,
            y1: 1.0,
        },
        lines,
        rows: rows
            .iter()
            .map(|row| row.iter().map(|cell| cell.to_string()).collect())
            .collect(),
    }
}

#[test]
fn markdown_puts_a_table_where_its_first_line_was() {
    let mut text = text_of(
        ["Caption", "Name", "Note", "a|b", "first", "second", "After"]
            .into_iter()
            .map(line)
            .collect(),
    );
    text.tables = vec![table(
        vec![1, 2, 3, 4, 5],
        &[&["Name", "Note"], &["a|b", "first second"]],
    )];
    assert_eq!(
        text.to_markdown(),
        "Caption\n\n| Name | Note |\n| --- | --- |\n| a\\|b | first second |\n\nAfter"
    );
}

#[test]
fn markdown_without_tables_is_the_plain_text() {
    let text = text_of(vec![line("one"), line("two")]);
    assert_eq!(text.to_markdown(), text.to_plain_string());
}

#[test]
fn a_backslash_in_a_cell_cannot_escape_its_closing_pipe() {
    let mut text = text_of(vec![line("a"), line("b\\"), line("c"), line("d")]);
    text.tables = vec![table(vec![0, 1, 2, 3], &[&["a", "b\\"], &["c", "d"]])];
    assert_eq!(
        text.to_markdown(),
        "| a | b\\\\ |\n| --- | --- |\n| c | d |"
    );
}
