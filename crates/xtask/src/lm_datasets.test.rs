use super::*;

const SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn row(extra: &str) -> String {
    format!("{HEADER}\nko\thttps://example.org/data/1\tcsv\tanswer\t{SHA}\t10{extra}\n")
}

fn dataset() -> Dataset {
    parse_datasets(&row("")).unwrap().remove(0)
}

#[test]
fn a_manifest_row_parses() {
    let dataset = dataset();
    assert_eq!(dataset.lang, Lang::Korean);
    assert_eq!(dataset.page, "https://example.org/data/1");
    assert_eq!(dataset.column, "answer");
}

#[test]
fn bad_rows_are_refused() {
    assert!(parse_datasets("nope\n").is_err());
    assert!(parse_datasets(&row("\textra")).is_err());
    assert!(parse_datasets(&row("").replace("ko\t", "xx\t")).is_err());
    assert!(parse_datasets(&row("").replace("https://", "ftp://")).is_err());
    assert!(parse_datasets(&row("").replace("\tanswer\t", "\t\t")).is_err());
    assert!(parse_datasets(&row("").replace(SHA, "abc")).is_err());
    assert!(parse_datasets(&row("").replace("\tcsv\t", "\txml\t")).is_err());
}

#[test]
fn the_committed_manifest_parses() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("lm/datasets.tsv");
    let datasets = parse_datasets(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut pinned: Vec<&String> = datasets.iter().map(|dataset| &dataset.sha256).collect();
    pinned.sort();
    pinned.dedup();
    assert_eq!(pinned.len(), datasets.len());
}

#[test]
fn only_the_named_column_is_read() {
    let csv =
        "\u{FEFF}question,answer,date\r\nasked one,told one,2020\r\nasked two,told two,2021\r\n";
    assert_eq!(
        lines_of(&dataset(), csv.as_bytes()).unwrap(),
        ["told one", "told two"]
    );
}

#[test]
fn a_quoted_cell_keeps_its_commas_quotes_and_line_breaks() {
    let csv = "question,answer\r\n\"a, b\",\"first, \"\"so\"\"\r\nsecond\nthird\"\r\nq,last";
    assert_eq!(
        lines_of(&dataset(), csv.as_bytes()).unwrap(),
        ["first, \"so\"", "second", "third", "last"]
    );
}

#[test]
fn a_row_cut_before_the_column_gives_nothing() {
    let csv = "question,answer\nonly\nq,a\n";
    assert_eq!(lines_of(&dataset(), csv.as_bytes()).unwrap(), ["a"]);
}

#[test]
fn a_file_without_the_column_is_refused() {
    assert!(lines_of(&dataset(), b"question,date\nq,2020\n").is_err());
}

#[test]
fn a_file_that_is_not_in_the_cache_names_the_page_to_fetch_it_from() {
    let error = load(Path::new("/nonexistent"), &dataset()).unwrap_err();
    assert!(error.to_string().contains("https://example.org/data/1"));
}

fn json_lines() -> Dataset {
    parse_datasets(&row("").replace("\tcsv\t", "\tjsonl\t"))
        .unwrap()
        .remove(0)
}

#[test]
fn a_file_of_json_lines_gives_the_named_string_of_every_line() {
    let text = concat!(
        "{\"question\":\"asked\",\"answer\":\"told \\\"so\\\"\\nand more\"}\n",
        "\n",
        "{\"answer\": \"last\", \"question\": \"asked\"}"
    );
    assert_eq!(
        lines_of(&json_lines(), text.as_bytes()).unwrap(),
        ["told \"so\"", "and more", "last"]
    );
}

#[test]
fn a_json_line_without_the_string_is_refused() {
    assert!(lines_of(&json_lines(), b"{\"question\":\"asked\"}").is_err());
}
