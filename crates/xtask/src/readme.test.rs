use super::*;

#[test]
fn an_identical_copy_passes() {
    assert!(copy_problems(b"# ocrleaf\n", b"# ocrleaf\n", false).is_empty());
}

#[test]
fn a_symlink_left_as_a_text_file_fails() {
    assert_eq!(
        copy_problems(b"# ocrleaf\n", b"../../README.md", false).len(),
        1
    );
}

#[test]
fn a_symlink_fails_even_where_it_reads_as_the_readme() {
    assert_eq!(copy_problems(b"# ocrleaf\n", b"# ocrleaf\n", true).len(), 1);
}

#[test]
fn line_ending_changes_fail() {
    assert_eq!(
        copy_problems(b"# ocrleaf\n", b"# ocrleaf\r\n", false).len(),
        1
    );
}

#[test]
fn a_missing_korean_readme_fails() {
    assert_eq!(
        translation_problems("[한국어](README.ko.md)", None).len(),
        1
    );
}

#[test]
fn readmes_that_link_each_other_pass() {
    assert!(
        translation_problems("[한국어](README.ko.md)", Some("[English](README.md)")).is_empty()
    );
}

#[test]
fn each_missing_link_fails() {
    assert_eq!(
        translation_problems("# ocrleaf", Some("# ocrleaf")).len(),
        2
    );
}

#[test]
fn absolute_and_anchor_links_pass() {
    assert!(
        link_problems("[a](https://x/README.ko.md) [b](#license) ![c](https://x/c.png)").is_empty()
    );
}

#[test]
fn each_relative_link_fails() {
    assert_eq!(link_problems("[a](README.ko.md) ![b](docs/b.png)").len(), 2);
}

#[test]
fn a_readme_holding_the_current_text_passes() {
    let readme = "Read:\n\n```text\nfirst line\nsecond line\n```\n";
    assert!(example_problems("README.md", readme, "a.png", "first line\nsecond line").is_empty());
}

#[test]
fn a_readme_holding_older_text_fails() {
    let readme = "```text\nfirst line\nsecond lime\n```\n";
    assert_eq!(
        example_problems("README.md", readme, "a.png", "first line\nsecond line").len(),
        1
    );
}

#[test]
fn a_readme_holding_only_part_of_the_text_fails() {
    let readme = "```text\nfirst line\n```\n";
    assert_eq!(
        example_problems("README.md", readme, "a.png", "first line\nsecond line").len(),
        1
    );
}
