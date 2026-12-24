use super::*;

const SHA: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const COMMIT: &str = "1111111111111111111111111111111111111111";

fn row(extra: &str) -> String {
    format!("{HEADER}\nko\tacme/laws\t{COMMIT}\tkr/a b.md\t{SHA}\t10{extra}\n")
}

#[test]
fn a_manifest_row_parses() {
    let sources = parse_sources(&row("")).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].lang, Lang::Korean);
    assert_eq!(
        url(&sources[0]),
        format!("https://raw.githubusercontent.com/acme/laws/{COMMIT}/kr/a%20b.md")
    );
}

#[test]
fn bad_rows_are_refused() {
    assert!(parse_sources("nope\n").is_err());
    assert!(parse_sources(&row("\textra")).is_err());
    assert!(parse_sources(&row("").replace("ko\t", "xx\t")).is_err());
    assert!(parse_sources(&row("").replace(COMMIT, "abc")).is_err());
}

#[test]
fn the_committed_manifest_parses_and_covers_every_language() {
    let tsv = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("lm/sources.tsv"))
        .unwrap();
    let sources = parse_sources(&tsv).unwrap();
    for lang in [Lang::Korean, Lang::Chinese, Lang::Japanese, Lang::English] {
        assert!(sources.iter().any(|source| source.lang == lang));
    }
    let mut files: Vec<(&String, &String)> = sources.iter().map(|s| (&s.repo, &s.path)).collect();
    files.sort();
    files.dedup();
    assert_eq!(files.len(), sources.len());
}

#[test]
fn json_strings_are_unescaped_with_surrogate_pairs() {
    let json = r#"{"a": 1, "contents": "Aあ\n😀 \"q\"", "b": "x"}"#;
    assert_eq!(
        json_string_after(json, "contents").unwrap(),
        "A\u{3042}\n\u{1F600} \"q\""
    );
    assert_eq!(json_string_after(json, "missing"), None);
}

#[test]
fn gutenberg_text_loses_its_header_and_footer() {
    let text =
        "license\n*** START OF THE PROJECT ***\nbody line\n*** END OF THE PROJECT ***\nfooter";
    let lines = lines_of(Lang::English, text.as_bytes());
    assert_eq!(lines, vec!["body line"]);
}

#[test]
fn markup_goes_and_spaces_follow_each_language() {
    assert_eq!(
        clean_line(Lang::Korean, "## \u{c81c}1\u{c870}  (\u{baa9}\u{c801})"),
        "\u{c81c}1\u{c870} (\u{baa9}\u{c801})"
    );
    assert_eq!(
        clean_line(
            Lang::Chinese,
            "\u{7b2c}\u{4e00}\u{6761}\u{3000}\u{603b}\u{5219}"
        ),
        "\u{7b2c}\u{4e00}\u{6761}\u{603b}\u{5219}"
    );
    assert_eq!(
        clean_line(Lang::Chinese, "\u{7b2c}1\u{6761} \u{603b}\u{5219}"),
        "\u{7b2c}1\u{6761}\u{603b}\u{5219}"
    );
    assert_eq!(clean_line(Lang::English, "  a  *b*  c "), "a b c");
    assert_eq!(
        clean_line(Lang::English, "see [law](http://x/y) now"),
        "see [law] now".replace(['[', ']'], "")
    );
}

#[test]
fn a_rule_drawn_with_a_mark_is_left_out() {
    assert_eq!(clean_line(Lang::Korean, "a-b ----- c"), "a-b  c");
    assert_eq!(
        clean_line(Lang::English, "so--then ====== end..."),
        "so--then  end..."
    );
    assert_eq!(clean_line(Lang::English, "aaa 1000"), "aaa 1000");
}

#[test]
fn a_link_target_is_dropped() {
    assert_eq!(strip_links("a [b](c) d"), "a [b] d");
}

#[test]
fn paths_are_percent_encoded_by_byte() {
    assert_eq!(encode_path("a/\u{c0}[1].md"), "a/%C3%80%5B1%5D.md");
    assert_eq!(encode_path("a/%E3%80%8A.md"), "a/%E3%80%8A.md");
}

#[test]
fn a_letter_is_at_home_only_in_a_language_that_writes_it() {
    assert!(is_at_home(Lang::English, '\u{f1}'));
    assert!(!is_at_home(Lang::Japanese, '\u{f1}'));
    assert!(is_at_home(Lang::Japanese, '\u{d7}'));
    assert!(is_at_home(Lang::Korean, '\u{ac00}'));
    assert!(!is_at_home(Lang::Chinese, '\u{ac00}'));
    assert!(is_at_home(Lang::Japanese, '\u{3042}'));
    assert!(!is_at_home(Lang::Korean, '\u{30a2}'));
    assert!(is_at_home(Lang::Korean, '\u{30fb}'));
    assert!(is_at_home(Lang::Chinese, 'a'));
}
