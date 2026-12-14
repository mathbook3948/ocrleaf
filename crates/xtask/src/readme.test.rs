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
