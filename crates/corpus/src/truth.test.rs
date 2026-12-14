use super::*;

fn sample() -> Truth {
    Truth {
        lines: vec![
            TruthLine {
                block: 0,
                kind: BlockKind::Title,
                rect: Rect::new(10.0, 20.0, 300.0, 60.5),
                text: "Quarterly report".to_string(),
            },
            TruthLine {
                block: 1,
                kind: BlockKind::Cell,
                rect: Rect::new(10.0, 80.0, 90.0, 120.0),
                text: "a b".to_string(),
            },
        ],
    }
}

#[test]
fn tsv_round_trips() {
    let truth = sample();
    assert_eq!(Truth::parse(&truth.to_tsv()).unwrap(), truth);
}

#[test]
fn parse_orders_by_the_order_column() {
    let tsv = format!("{HEADER}\n1\t1\tcell\t0\t0\t1\t1\tsecond\n0\t0\ttitle\t0\t0\t1\t1\tfirst\n");
    let truth = Truth::parse(&tsv).unwrap();
    assert_eq!(truth.text(), "first\nsecond");
}

#[test]
fn missing_header_is_an_error() {
    assert!(Truth::parse("0\t0\ttitle\t0\t0\t1\t1\tx\n").is_err());
}

#[test]
fn short_row_is_an_error() {
    let error = Truth::parse(&format!("{HEADER}\n0\t0\ttitle\n")).unwrap_err();
    assert_eq!(error.to_string(), "truth line 2: expected 8 columns");
}

#[test]
fn unknown_kind_is_an_error() {
    assert!(Truth::parse(&format!("{HEADER}\n0\t0\tfigure\t0\t0\t1\t1\tx\n")).is_err());
}
