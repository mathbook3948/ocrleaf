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
