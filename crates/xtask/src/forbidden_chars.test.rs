use super::*;

#[test]
fn reports_line_and_name_of_each_forbidden_char() {
    let text = "plain - hyphen\na \u{2014} b\n\u{300C}quoted\u{300D}";

    assert_eq!(
        forbidden_chars_in(text),
        vec![
            ForbiddenChar {
                line: 2,
                name: "em dash"
            },
            ForbiddenChar {
                line: 3,
                name: "left corner bracket"
            },
            ForbiddenChar {
                line: 3,
                name: "right corner bracket"
            },
        ]
    );
}

#[test]
fn allows_ascii_punctuation() {
    assert!(forbidden_chars_in("a - b <T> . * | ~").is_empty());
}

#[test]
fn skips_vendored_skills() {
    assert!(is_vendored(".claude/skills/rigor-mode/SKILL.md"));
}

#[test]
fn checks_project_files_next_to_vendored_ones() {
    assert!(!is_vendored("crates/ocrleaf/src/lib.rs"));
    assert!(!is_vendored("docs/README.md"));
}

#[test]
fn skips_quoted_sources_only() {
    assert!(is_quoted_source(".github/assets/constitution.html"));
    assert!(!is_quoted_source(".github/assets/showcase.py"));
}

#[test]
fn names_the_truth_of_a_corpus_page_only() {
    assert!(is_page_truth("eval/pages/ko-official.tsv"));
    assert!(is_page_truth("eval/pages/ko-official.chars.tsv"));
    assert!(!is_page_truth("eval/fonts.tsv"));
    assert!(!is_page_truth("eval/renders/SOURCE.md"));
    assert!(!is_page_truth("crates/xtask/src/page_specs.rs"));
}

#[test]
fn the_truth_of_a_corpus_page_keeps_the_two_middle_dots_alone() {
    assert!(forbidden_chars_in_page_truth("a\u{00B7}b\u{318D}c\n").is_empty());
    for (forbidden, name) in FORBIDDEN {
        let found = forbidden_chars_in_page_truth(&format!("a\n{forbidden}\n"));
        let kept = ["middle dot", "hangul middle dot"].contains(&name);
        let expected = if kept {
            Vec::new()
        } else {
            vec![ForbiddenChar { line: 2, name }]
        };
        assert_eq!(found, expected);
    }
}

#[test]
fn finds_the_lines_inside_text_blocks() {
    let text = "prose\n```text\nread\nlines\n```\nprose\n```rust\ncode\n```\n";
    assert_eq!(text_block_lines(text), vec![3, 4]);
}

#[test]
fn an_unclosed_text_block_runs_to_the_end() {
    assert_eq!(text_block_lines("```text\nread\n"), vec![2]);
}
