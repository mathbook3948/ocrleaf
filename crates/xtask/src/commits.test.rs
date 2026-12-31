use super::*;

#[test]
fn accepts_conventional_subjects() {
    for subject in [
        "fix: drop a stale key",
        "fix(table): drop an empty row",
        "refactor(numbering)!: rename the label reader",
        "docs(changelog): record a fix",
        "chore(deps): bump quick-xml from 0.42.0 to 0.43.0",
    ] {
        assert!(parse_subject(subject).is_some(), "{subject}");
    }
}

#[test]
fn rejects_subjects_outside_the_convention() {
    for subject in [
        "Fix a stale key",
        "feature: add a thing",
        "fix(Index): drop a stale key",
        "fix(): drop a stale key",
        "fix:  drop a stale key",
        "fix: ",
        "fix(index) drop a stale key",
    ] {
        assert!(parse_subject(subject).is_none(), "{subject}");
    }
}

#[test]
fn reads_the_type_and_the_breaking_mark() {
    assert_eq!(
        parse_subject("feat(index)!: drop the old format"),
        Some(Subject {
            kind: "feat",
            breaking: true
        })
    );
}

#[test]
fn requires_the_changelog_with_a_feat_commit() {
    assert_eq!(
        commit_problems(
            "feat(table): keep merged cells",
            &["crates/ocrleaf/src/lib.rs"]
        )
        .len(),
        1
    );
    assert!(
        commit_problems(
            "feat(table): keep merged cells",
            &["crates/ocrleaf/src/lib.rs", "CHANGELOG.md"]
        )
        .is_empty()
    );
}

#[test]
fn requires_the_changelog_with_a_breaking_commit_of_any_type() {
    assert_eq!(
        commit_problems("refactor!: rename Document", &["src/lib.rs"]).len(),
        1
    );
}

#[test]
fn lets_a_feat_commit_to_unpublished_tools_docs_and_ci_leave_the_changelog_alone() {
    assert!(
        commit_problems(
            "feat(xtask): check the docs index",
            &[
                "crates/ocrleaf-wasm/src/lib.rs",
                "crates/xtask/src/main.rs",
                "fuzz/fuzz_targets/convert.rs",
                "docs/quality/check-tiers.md",
                "guards/no-comments.yml",
                "guard-tests/no-comments-test.yml",
                ".agents/skills/tdd/SKILL.md",
                ".github/workflows/check.yml",
                "mise.toml",
                "web/src/main.ts",
                "wrangler.jsonc",
            ]
        )
        .is_empty()
    );
    assert!(
        commit_problems("feat!: drop an xtask guard", &["crates/xtask/src/main.rs"]).is_empty()
    );
}

#[test]
fn requires_the_changelog_once_a_feat_commit_also_touches_the_published_crate() {
    for published in [
        "crates/ocrleaf/src/lib.rs",
        "Cargo.toml",
        "Cargo.lock",
        "README.md",
    ] {
        assert_eq!(
            commit_problems(
                "feat(xtask): check the docs index",
                &["crates/xtask/src/main.rs", published]
            )
            .len(),
            1,
            "{published}"
        );
    }
}

#[test]
fn lets_other_types_leave_the_changelog_alone() {
    assert!(commit_problems("fix(list): keep the numbering", &["src/bind.rs"]).is_empty());
}

#[test]
fn the_commit_message_hook_skips_merges_fixups_and_squashes() {
    for subject in ["Merge branch 'main'", "fixup! feat: a", "squash! feat: a"] {
        assert!(message_problems(subject, &[]).is_empty(), "{subject}");
    }
}

#[test]
fn a_pushed_commit_is_checked_whatever_its_subject_starts_with() {
    for subject in [
        "Merge in new table API",
        "fixup! feat: a",
        "squash! feat: a",
    ] {
        assert_eq!(
            commit_problems(subject, &["crates/ocrleaf/src/lib.rs"]).len(),
            1,
            "{subject}"
        );
    }
}

#[test]
fn reports_a_subject_outside_the_convention() {
    assert_eq!(commit_problems("Add a thing", &["CHANGELOG.md"]).len(), 1);
}
