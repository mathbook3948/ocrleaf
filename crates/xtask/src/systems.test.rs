use super::*;

fn tree(files: &[(&str, &str)]) -> BTreeMap<String, String> {
    files
        .iter()
        .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
        .collect()
}

fn plain() -> BTreeMap<String, String> {
    tree(&[
        ("crates/reader/src/lib.rs", "mod page;\n"),
        ("crates/xtask/src/systems.rs", "pub fn choose() {}\n"),
        ("crates/reader/src/page.rs", "pub fn read() {}\n"),
        (
            "crates/reader/src/files.rs",
            "#[cfg(windows)]\nfn open() {}\n#[cfg(test)]\n#[path = \"files.test.rs\"]\nmod tests;\n",
        ),
        (
            "crates/reader/src/files.test.rs",
            "#[test]\nfn opens() {}\n",
        ),
    ])
}

#[test]
fn a_source_without_a_platform_condition_stays_on_linux() {
    assert!(!needs_every_system(
        &["crates/reader/src/page.rs"],
        &plain()
    ));
}

#[test]
fn a_source_with_a_platform_condition_runs_on_every_system() {
    assert!(needs_every_system(
        &["crates/reader/src/files.rs"],
        &plain()
    ));
}

#[test]
fn one_platform_file_among_plain_ones_is_enough() {
    let changed = [
        "docs/a.md",
        "crates/reader/src/page.rs",
        "crates/reader/src/files.rs",
    ];

    assert!(needs_every_system(&changed, &plain()));
}

#[test]
fn a_test_module_of_a_platform_file_is_not_a_platform_module() {
    assert!(!needs_every_system(
        &["crates/reader/src/files.test.rs"],
        &plain()
    ));
}

#[test]
fn a_module_declared_under_a_platform_condition_runs_on_every_system() {
    let sources = tree(&[
        (
            "crates/reader/src/lib.rs",
            "#[cfg(windows)]\npub(crate) mod pipes;\n#[cfg(unix)]\n#[path = \"nix/open.rs\"]\nmod open;\n",
        ),
        (
            "crates/reader/src/os.rs",
            "const OPEN: &str = \"#[\";\n#[cfg(target_os = \"macos\")]\nmod mac;\n",
        ),
        ("crates/reader/src/pipes.rs", ""),
        ("crates/reader/src/pipes/named.rs", ""),
        ("crates/reader/src/nix/open.rs", ""),
        ("crates/reader/src/os/mac.rs", ""),
    ]);

    for path in [
        "crates/reader/src/pipes.rs",
        "crates/reader/src/pipes/named.rs",
        "crates/reader/src/nix/open.rs",
        "crates/reader/src/os/mac.rs",
    ] {
        assert!(needs_every_system(&[path], &sources), "{path}");
    }
}

#[test]
fn every_way_to_write_a_platform_condition_counts() {
    for text in [
        "#![cfg(unix)]",
        "#[cfg(not(windows))]\nfn a() {}",
        "#[cfg(any(test, all(target_family = \"unix\", debug_assertions)))]\nfn a() {}",
        "#[cfg_attr(target_os = \"windows\", allow(dead_code))]\nfn a() {}",
        "fn a() -> bool { cfg!(target_arch = \"aarch64\") }",
        "fn a() -> bool { cfg! ( windows ) }",
        "fn a() { std::env::var(\"CARGO_CFG_TARGET_OS\"); }",
    ] {
        let sources = tree(&[("crates/reader/src/a.rs", text)]);

        assert!(
            needs_every_system(&["crates/reader/src/a.rs"], &sources),
            "{text}"
        );
    }
}

#[test]
fn a_condition_that_names_no_platform_does_not_count() {
    for text in [
        "#[cfg(test)]\nmod tests;",
        "#[cfg(debug_assertions)]\nfn a() {}",
        "#[cfg(feature = \"windows_like\")]\nfn a() {}",
        "fn windows() {}\nfn unix() {}",
    ] {
        let sources = tree(&[("crates/reader/src/a.rs", text)]);

        assert!(
            !needs_every_system(&["crates/reader/src/a.rs"], &sources),
            "{text}"
        );
    }
}

#[test]
fn a_file_that_can_change_the_build_runs_on_every_system() {
    for path in [
        "Cargo.lock",
        "Cargo.toml",
        "crates/reader/Cargo.toml",
        "crates/reader/build.rs",
        "crates/reader/src/removed.rs",
        ".github/workflows/check.yml",
        "crates/xtask/src/systems.rs",
        ".gitattributes",
        "mise.toml",
    ] {
        assert!(needs_every_system(&[path], &plain()), "{path}");
    }
}

#[test]
fn a_file_every_system_reads_alike_stays_on_linux() {
    for path in [
        "README.md",
        "docs/quality/check-tiers.md",
        "guards/naming.yml",
        "guard-tests/naming-test.yml",
        ".github/workflows/release.yml",
        "crates/reader/README.md",
        "crates/reader/tests/fixtures/page.bin",
        "web/index.html",
        "web/src/main.ts",
        "wrangler.jsonc",
    ] {
        assert!(!needs_every_system(&[path], &plain()), "{path}");
    }
}

#[test]
fn an_empty_or_cut_off_list_runs_on_every_system() {
    let many = vec!["crates/reader/src/page.rs"; TOO_MANY_TO_LIST];

    assert!(needs_every_system(&[], &plain()));
    assert!(needs_every_system(&many, &plain()));
}

#[test]
fn a_call_into_the_math_library_of_the_system_runs_on_every_system() {
    for text in [
        "fn a(x: f32) -> f32 { x.sin() }",
        "fn a(x: f64) -> f64 { f64::powf(x, 0.3) }",
        "fn a(x: f32) -> f32 {\n    (x + 1.0)\n        .ln()\n}",
    ] {
        assert!(calls_system_math(text), "{text}");
    }
    for text in [
        "fn a(x: f32) -> f32 { x.sqrt().mul_add(2.0, 1.0) }",
        "fn a(x: f32) -> f32 { crate::trig::sin(x) }",
        "fn sin(x: f32) -> f32 { x }",
        "fn a(log: &Log) { log.push(1) }",
    ] {
        assert!(!calls_system_math(text), "{text}");
    }
    let sources = tree(&[(
        "crates/pages/src/artwork.rs",
        "fn a(x: f32) -> f32 { x.cos() }",
    )]);
    assert!(needs_every_system(
        &["crates/pages/src/artwork.rs"],
        &sources
    ));
}
