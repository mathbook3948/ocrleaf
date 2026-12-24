use std::error::Error;
use std::path::Path;

use crate::fonts::sha256_hex;
use crate::lm_sources;
use crate::lm_sources::Lang;

pub const DATASETS_TSV: &str = "crates/xtask/lm/datasets.tsv";
const HEADER: &str = "lang\tpage\tformat\tcolumn\tsha256\tbytes";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Csv,
    JsonLines,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::JsonLines => "jsonl",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dataset {
    pub lang: Lang,
    pub page: String,
    pub format: Format,
    pub column: String,
    pub sha256: String,
}

pub fn parse_datasets(tsv: &str) -> Result<Vec<Dataset>, String> {
    let mut rows = tsv.lines();
    if rows.next() != Some(HEADER) {
        return Err(format!("{DATASETS_TSV}: missing header"));
    }
    let mut datasets = Vec::new();
    for (index, row) in rows.enumerate() {
        let fields: Vec<&str> = row.split('\t').collect();
        let [lang, page, format, column, sha256, _bytes] = fields[..] else {
            return Err(format!("{DATASETS_TSV}:{}: expected 6 columns", index + 2));
        };
        let format = match format {
            "csv" => Format::Csv,
            "jsonl" => Format::JsonLines,
            _ => return Err(format!("{DATASETS_TSV}:{}: unknown format", index + 2)),
        };
        let lang = lm_sources::lang_of(lang)
            .ok_or_else(|| format!("{DATASETS_TSV}:{}: unknown language", index + 2))?;
        if !lm_sources::is_hex(sha256, 64) || !page.starts_with("https://") || column.is_empty() {
            return Err(format!(
                "{DATASETS_TSV}:{}: bad page, column, or SHA-256",
                index + 2
            ));
        }
        datasets.push(Dataset {
            lang,
            page: page.to_string(),
            format,
            column: column.to_string(),
            sha256: sha256.to_string(),
        });
    }
    Ok(datasets)
}

pub fn load(workspace_root: &Path, dataset: &Dataset) -> Result<Vec<u8>, Box<dyn Error>> {
    let stored = workspace_root.join(lm_sources::CACHE).join(format!(
        "{}.{}",
        dataset.sha256,
        dataset.format.extension()
    ));
    let Ok(bytes) = std::fs::read(&stored) else {
        return Err(format!(
            "{} is missing: download the file of {} in a browser and save it under that name",
            stored.display(),
            dataset.page
        )
        .into());
    };
    let actual = sha256_hex(&bytes);
    if actual != dataset.sha256 {
        return Err(format!(
            "{}: SHA-256 is {actual}, but {} is pinned",
            stored.display(),
            dataset.sha256
        )
        .into());
    }
    Ok(bytes)
}

fn records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text
        .strip_prefix('\u{FEFF}')
        .unwrap_or(text)
        .chars()
        .peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                cell.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() => quoted = true,
            ',' if !quoted => record.push(std::mem::take(&mut cell)),
            '\r' if !quoted && chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                record.push(std::mem::take(&mut cell));
                records.push(std::mem::take(&mut record));
            }
            other => cell.push(other),
        }
    }
    if !cell.is_empty() || !record.is_empty() {
        record.push(cell);
        records.push(record);
    }
    records
}

fn cells_of(dataset: &Dataset, text: &str) -> Result<Vec<String>, String> {
    match dataset.format {
        Format::Csv => {
            let mut records = records(text).into_iter();
            let at = records
                .next()
                .and_then(|header| header.iter().position(|name| *name == dataset.column))
                .ok_or_else(|| format!("{}: no column {}", dataset.page, dataset.column))?;
            Ok(records
                .filter_map(|mut record| (record.len() > at).then(|| record.swap_remove(at)))
                .collect())
        }
        Format::JsonLines => text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(|line| {
                lm_sources::json_string_after(line, &dataset.column)
                    .ok_or_else(|| format!("{}: a line has no {}", dataset.page, dataset.column))
            })
            .collect(),
    }
}

pub fn lines_of(dataset: &Dataset, bytes: &[u8]) -> Result<Vec<String>, String> {
    let text = String::from_utf8_lossy(bytes);
    Ok(cells_of(dataset, &text)?
        .iter()
        .flat_map(|cell| lm_sources::clean_lines(dataset.lang, cell))
        .collect())
}

#[cfg(test)]
#[path = "lm_datasets.test.rs"]
mod tests;
