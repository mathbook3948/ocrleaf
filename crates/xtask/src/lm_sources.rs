use std::error::Error;
use std::path::Path;

use crate::fetch;

pub const SOURCES_TSV: &str = "crates/xtask/lm/sources.tsv";
pub const CACHE: &str = ".cache/lm";
const HEADER: &str = "lang\trepo\tcommit\tpath\tsha256\tbytes";
const RAW_ROOT: &str = "https://raw.githubusercontent.com";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Korean,
    Chinese,
    Japanese,
    English,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub lang: Lang,
    pub repo: String,
    pub commit: String,
    pub path: String,
    pub sha256: String,
}

pub fn is_at_home(lang: Lang, c: char) -> bool {
    match c as u32 {
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7A3 => lang == Lang::Korean,
        0x3041..=0x309F | 0x30A1..=0x30FA | 0x30FC..=0x30FF => lang == Lang::Japanese,
        0xC0..=0x24F => lang == Lang::English || !c.is_alphabetic(),
        _ => true,
    }
}

pub fn lang_of(code: &str) -> Option<Lang> {
    match code {
        "ko" => Some(Lang::Korean),
        "zh" => Some(Lang::Chinese),
        "ja" => Some(Lang::Japanese),
        "en" => Some(Lang::English),
        _ => None,
    }
}

pub fn is_hex(text: &str, length: usize) -> bool {
    text.len() == length && text.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn parse_sources(tsv: &str) -> Result<Vec<Source>, String> {
    let mut rows = tsv.lines();
    if rows.next() != Some(HEADER) {
        return Err(format!("{SOURCES_TSV}: missing header"));
    }
    let mut sources = Vec::new();
    for (index, row) in rows.enumerate() {
        let fields: Vec<&str> = row.split('\t').collect();
        let [lang, repo, commit, path, sha256, _bytes] = fields[..] else {
            return Err(format!("{SOURCES_TSV}:{}: expected 6 columns", index + 2));
        };
        let lang = lang_of(lang)
            .ok_or_else(|| format!("{SOURCES_TSV}:{}: unknown language", index + 2))?;
        if !is_hex(commit, 40) || !is_hex(sha256, 64) {
            return Err(format!(
                "{SOURCES_TSV}:{}: bad commit or SHA-256",
                index + 2
            ));
        }
        sources.push(Source {
            lang,
            repo: repo.to_string(),
            commit: commit.to_string(),
            path: path.to_string(),
            sha256: sha256.to_string(),
        });
    }
    Ok(sources)
}

pub fn encode_path(path: &str) -> String {
    let bytes = path.as_bytes();
    let mut out = String::new();
    for (at, &byte) in bytes.iter().enumerate() {
        let escaped = byte == b'%'
            && bytes.len() > at + 2
            && bytes[at + 1].is_ascii_hexdigit()
            && bytes[at + 2].is_ascii_hexdigit();
        if escaped
            || byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/')
        {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

pub fn url(source: &Source) -> String {
    format!(
        "{RAW_ROOT}/{}/{}/{}",
        source.repo,
        source.commit,
        encode_path(&source.path)
    )
}

pub fn load(workspace_root: &Path, source: &Source) -> Result<Vec<u8>, Box<dyn Error>> {
    fetch::cached(
        &workspace_root.join(CACHE),
        &format!("{}.txt", source.sha256),
        &url(source),
        &source.sha256,
    )
}

pub fn json_string_after(text: &str, key: &str) -> Option<String> {
    let at = text.find(&format!("\"{key}\""))? + key.len() + 2;
    let rest = text[at..].trim_start().strip_prefix(':')?.trim_start();
    let mut chars = rest.strip_prefix('"')?.chars();
    let mut out = String::new();
    let mut pending_high: Option<u32> = None;
    while let Some(c) = chars.next() {
        let unit = match c {
            '"' => break,
            '\\' => match chars.next()? {
                'n' => u32::from('\n'),
                't' => u32::from('\t'),
                'r' => u32::from('\r'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    u32::from_str_radix(&hex, 16).ok()?
                }
                other => u32::from(other),
            },
            other => u32::from(other),
        };
        match (pending_high.take(), unit) {
            (Some(high), low @ 0xDC00..=0xDFFF) => {
                out.push(char::from_u32(
                    0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00),
                )?);
            }
            (_, high @ 0xD800..=0xDBFF) => pending_high = Some(high),
            (_, other) => out.push(char::from_u32(other).unwrap_or(' ')),
        }
    }
    Some(out)
}

fn gutenberg_body(text: &str) -> &str {
    let start = text
        .find("*** START OF")
        .and_then(|at| text[at..].find('\n').map(|end| at + end))
        .unwrap_or(0);
    let end = text.find("*** END OF").unwrap_or(text.len());
    &text[start.min(end)..end]
}

const RULE_RUN: usize = 3;
const MARKUP: [char; 8] = ['#', '*', '|', '`', '>', '_', '[', ']'];

fn strip_links(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        out.push_str(&rest[..at + 1]);
        match rest[at + 2..].find(')') {
            Some(end) => rest = &rest[at + 3 + end..],
            None => {
                rest = &rest[at + 2..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_cjk_side(c: char) -> bool {
    !c.is_ascii()
}

pub fn clean_line(lang: Lang, line: &str) -> String {
    let stripped = strip_links(line);
    let mut tokens: Vec<char> = Vec::new();
    let mut pending_space = false;
    for c in stripped.chars() {
        if MARKUP.contains(&c) {
            continue;
        }
        if c.is_whitespace() {
            pending_space = !tokens.is_empty();
            continue;
        }
        if c.is_control() {
            continue;
        }
        if pending_space {
            let joined = tokens.last().is_some_and(|&last| is_cjk_side(last)) && is_cjk_side(c);
            if !joined || lang == Lang::Korean {
                tokens.push(' ');
            }
            pending_space = false;
        }
        tokens.push(c);
    }
    without_drawn_rules(&tokens)
}

fn without_drawn_rules(tokens: &[char]) -> String {
    let mut out = String::new();
    let mut at = 0;
    while at < tokens.len() {
        let mark = tokens[at];
        let run = tokens[at..].iter().take_while(|&&c| c == mark).count();
        let drawn = run >= RULE_RUN && !mark.is_alphanumeric() && mark != '.';
        if !drawn {
            out.extend(&tokens[at..at + run]);
        }
        at += run;
    }
    out
}

pub fn lines_of(lang: Lang, bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let body: String = match lang {
        Lang::Japanese => json_string_after(&text, "contents").unwrap_or_default(),
        Lang::English => gutenberg_body(&text).to_string(),
        _ => text.into_owned(),
    };
    clean_lines(lang, &body)
}

pub fn clean_lines(lang: Lang, text: &str) -> Vec<String> {
    text.lines()
        .map(|line| clean_line(lang, line))
        .filter(|line| !line.is_empty())
        .collect()
}

#[cfg(test)]
#[path = "lm_sources.test.rs"]
mod tests;
