use super::*;

fn all_text(block: &Block<'static>, out: &mut Vec<&'static str>) {
    match block {
        Block::Title(text) | Block::Heading(text) | Block::Paragraph(text) => out.push(text),
        Block::List(list) => out.extend(list.items.iter().copied()),
        Block::Table(table) => out.extend(table.rows.iter().flat_map(|row| row.iter().copied())),
    }
}

#[test]
fn spec_names_match_the_corpus_page_list() {
    let mut names: Vec<&str> = SPECS.iter().map(|spec| spec.name).collect();
    names.sort_unstable();
    let mut expected = corpus::PAGES.to_vec();
    expected.sort_unstable();
    assert_eq!(names, expected);
}

#[test]
fn texts_hold_no_tab_or_line_break() {
    for spec in SPECS {
        let mut texts = Vec::new();
        for block in spec
            .header
            .iter()
            .chain(spec.columns.iter().flat_map(|column| column.iter()))
        {
            all_text(block, &mut texts);
        }
        assert!(!texts.is_empty());
        assert!(texts.iter().all(|text| !text.contains(['\t', '\n', '\r'])));
    }
}

#[test]
fn table_rows_match_their_column_widths() {
    for spec in SPECS {
        for block in spec.columns.iter().flat_map(|column| column.iter()) {
            if let Block::Table(table) = block {
                assert!(table.rows.iter().all(|row| row.len() == table.widths.len()));
            }
        }
    }
}
