use std::error::Error;
use std::path::Path;
use std::process::Command;

const VENDORED_PREFIXES: [&str; 1] = [".claude/skills/"];

const QUOTED_SOURCES: [&str; 1] = [".github/assets/constitution.html"];

const PAGE_TRUTHS: (&str, &str) = ("eval/pages/", ".tsv");

const PAGE_TRUTH_MARKS: [char; 2] = ['\u{00B7}', '\u{318D}'];

const READMES: [&str; 3] = ["README.md", "README.ko.md", "crates/ocrleaf/README.md"];

const FORBIDDEN: [(char, &str); 13] = [
    ('\u{2013}', "en dash"),
    ('\u{2014}', "em dash"),
    ('\u{00B7}', "middle dot"),
    ('\u{318D}', "hangul middle dot"),
    ('\u{30FB}', "katakana middle dot"),
    ('\u{3008}', "left angle bracket"),
    ('\u{3009}', "right angle bracket"),
    ('\u{300A}', "left double angle bracket"),
    ('\u{300B}', "right double angle bracket"),
    ('\u{300C}', "left corner bracket"),
    ('\u{300D}', "right corner bracket"),
    ('\u{300E}', "left white corner bracket"),
    ('\u{300F}', "right white corner bracket"),
];

#[derive(Debug, PartialEq, Eq)]
pub struct ForbiddenChar {
    pub line: usize,
    pub name: &'static str,
}

pub fn forbidden_chars_in(text: &str) -> Vec<ForbiddenChar> {
    text.lines()
        .enumerate()
        .flat_map(|(index, line)| {
            line.chars().filter_map(move |candidate| {
                FORBIDDEN
                    .iter()
                    .find(|(forbidden, _)| *forbidden == candidate)
                    .map(|(_, name)| ForbiddenChar {
                        line: index + 1,
                        name,
                    })
            })
        })
        .collect()
}

/// The forbidden characters of the truth of a corpus page, which keeps the two middle dots
/// that a Korean page sets between words and that the reader is measured on.
pub fn forbidden_chars_in_page_truth(text: &str) -> Vec<ForbiddenChar> {
    let kept: String = text
        .chars()
        .filter(|candidate| !PAGE_TRUTH_MARKS.contains(candidate))
        .collect();
    forbidden_chars_in(&kept)
}

pub fn is_vendored(path: &str) -> bool {
    VENDORED_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

/// A quoted source keeps the characters of the document it quotes.
pub fn is_quoted_source(path: &str) -> bool {
    QUOTED_SOURCES.contains(&path)
}

/// Whether a file is the truth of a corpus page, which `xtask pages` writes.
pub fn is_page_truth(path: &str) -> bool {
    path.starts_with(PAGE_TRUTHS.0) && path.ends_with(PAGE_TRUTHS.1)
}

/// The line numbers, counted from 1, that sit inside a ```text block. In a
/// README such a block holds what ocrleaf read from an example image, which
/// `xtask readme` checks against ocrleaf itself, so its characters are output
/// and not prose.
pub fn text_block_lines(text: &str) -> Vec<usize> {
    let mut inside = false;
    let mut lines = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if inside {
            if line == "```" {
                inside = false;
            } else {
                lines.push(index + 1);
            }
        } else if line == "```text" {
            inside = true;
        }
    }
    lines
}

pub fn run(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let listing = Command::new("git")
        .current_dir(workspace_root)
        .args([
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ])
        .output()?;
    if !listing.status.success() {
        return Err("git ls-files failed".into());
    }

    let mut violations = Vec::new();
    let project_files = String::from_utf8(listing.stdout)?;
    for path in project_files
        .split('\0')
        .filter(|path| !path.is_empty() && !is_vendored(path) && !is_quoted_source(path))
    {
        let Ok(bytes) = std::fs::read(workspace_root.join(path)) else {
            continue;
        };
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        let output_lines = if READMES.contains(&path) {
            text_block_lines(&text)
        } else {
            Vec::new()
        };
        let found = if is_page_truth(path) {
            forbidden_chars_in_page_truth(&text)
        } else {
            forbidden_chars_in(&text)
        };
        violations.extend(
            found
                .into_iter()
                .filter(|found| !output_lines.contains(&found.line))
                .map(|found| format!("{path}:{}: {}", found.line, found.name)),
        );
    }
    Ok(violations)
}

#[cfg(test)]
#[path = "forbidden_chars.test.rs"]
mod tests;
