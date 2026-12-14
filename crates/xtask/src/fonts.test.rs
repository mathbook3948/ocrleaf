use super::*;

const HASH: &str = "7ed9e8653a8ed04285d51dc343ffea6eb3d9c73afc27383ea8929ee4ffd03205";

#[test]
fn parses_rows() {
    let tsv = format!("name\tpath\tsha256\na\tofl/x/Y.ttf\t{HASH}\n");
    let fonts = parse_fonts(&tsv).unwrap();
    assert_eq!(fonts.len(), 1);
    assert_eq!(fonts[0].name, "a");
    assert_eq!(fonts[0].sha256, HASH);
}

#[test]
fn refuses_fonts_outside_ofl() {
    let tsv = format!("name\tpath\tsha256\na\tapache/x/Y.ttf\t{HASH}\n");
    assert!(parse_fonts(&tsv).is_err());
}

#[test]
fn refuses_a_bad_hash_or_header() {
    assert!(parse_fonts("name\tpath\tsha256\na\tofl/x.ttf\tabc\n").is_err());
    assert!(parse_fonts("a\tb\n").is_err());
}

#[test]
fn sha256_of_abc_matches_the_reference() {
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn url_escapes_brackets() {
    let entry = FontEntry {
        name: "n".to_string(),
        path: "ofl/a/A[wght].ttf".to_string(),
        sha256: HASH.to_string(),
    };
    assert!(url(&entry).ends_with("/ofl/a/A%5Bwght%5D.ttf"));
}

#[test]
fn a_wrong_hash_is_reported() {
    let entry = FontEntry {
        name: "n".to_string(),
        path: "ofl/a.ttf".to_string(),
        sha256: HASH.to_string(),
    };
    assert!(verified(b"abc".to_vec(), &entry).is_err());
}

#[test]
fn the_committed_font_list_parses() {
    let tsv = include_str!("../../../eval/fonts.tsv");
    assert!(parse_fonts(tsv).unwrap().len() >= 8);
}
