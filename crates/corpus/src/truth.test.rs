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
        chars: vec![
            TruthChar {
                line: 0,
                index: 0,
                rect: Rect::new(10.0, 20.0, 40.5, 60.0),
                ch: 'Q',
            },
            TruthChar {
                line: 1,
                index: 2,
                rect: Rect::new(30.0, 80.0, 90.0, 120.0),
                ch: '\u{AC00}',
            },
        ],
    }
}

#[test]
fn tsv_round_trips() {
    let truth = sample();
    let lines_only = Truth {
        chars: Vec::new(),
        ..truth.clone()
    };
    assert_eq!(Truth::parse(&truth.to_tsv()).unwrap(), lines_only);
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

#[test]
fn chars_tsv_round_trips() {
    let truth = sample();
    let mut parsed = Truth::parse(&truth.to_tsv()).unwrap();
    parsed.parse_chars(&truth.chars_to_tsv()).unwrap();
    assert_eq!(parsed, truth);
}

#[test]
fn chars_tsv_rejects_bad_rows() {
    let mut truth = Truth::default();
    assert!(truth.parse_chars("0\t0\t0\t0\t1\t1\tx\n").is_err());
    assert!(
        truth
            .parse_chars(&format!("{CHARS_HEADER}\n0\t0\t0\t0\t1\t1\txy\n"))
            .is_err()
    );
    assert!(
        truth
            .parse_chars(&format!("{CHARS_HEADER}\n0\t0\t0\t0\t1\n"))
            .is_err()
    );
}
