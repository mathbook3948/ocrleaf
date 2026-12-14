use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use sha2::Digest;
use sha2::Sha256;

const FONTS_TSV: &str = "eval/fonts.tsv";
const CACHE: &str = ".cache/fonts";
const RAW_ROOT: &str =
    "https://raw.githubusercontent.com/google/fonts/97b86ff6f36da243cc5de16185f9e82eebec2970";

#[derive(Debug, PartialEq, Eq)]
pub struct FontEntry {
    pub name: String,
    pub path: String,
    pub sha256: String,
}

pub fn parse_fonts(tsv: &str) -> Result<Vec<FontEntry>, String> {
    let mut rows = tsv.lines();
    if rows.next() != Some("name\tpath\tsha256") {
        return Err(format!("{FONTS_TSV}: missing header"));
    }
    rows.enumerate()
        .map(|(index, row)| {
            let fields: Vec<&str> = row.split('\t').collect();
            let [name, path, sha256] = fields[..] else {
                return Err(format!("{FONTS_TSV}:{}: expected 3 columns", index + 2));
            };
            if !path.starts_with("ofl/") {
                return Err(format!(
                    "{FONTS_TSV}:{}: only OFL fonts under ofl/",
                    index + 2
                ));
            }
            if sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(format!("{FONTS_TSV}:{}: bad SHA-256", index + 2));
            }
            Ok(FontEntry {
                name: name.to_string(),
                path: path.to_string(),
                sha256: sha256.to_string(),
            })
        })
        .collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub fn url(entry: &FontEntry) -> String {
    let path = entry.path.replace('[', "%5B").replace(']', "%5D");
    format!("{RAW_ROOT}/{path}")
}

fn verified(bytes: Vec<u8>, entry: &FontEntry) -> Result<Vec<u8>, String> {
    let actual = sha256_hex(&bytes);
    if actual == entry.sha256 {
        Ok(bytes)
    } else {
        Err(format!(
            "{}: SHA-256 is {actual}, but {FONTS_TSV} pins {}",
            entry.name, entry.sha256
        ))
    }
}

pub type FontFile = (String, Vec<u8>);

pub fn load_all(workspace_root: &Path) -> Result<Vec<FontFile>, Box<dyn Error>> {
    let tsv = fs::read_to_string(workspace_root.join(FONTS_TSV))?;
    let cache = workspace_root.join(CACHE);
    fs::create_dir_all(&cache)?;
    let mut fonts = Vec::new();
    for entry in parse_fonts(&tsv)? {
        let cached = cache.join(format!("{}.ttf", entry.name));
        let bytes = match fs::read(&cached)
            .ok()
            .and_then(|bytes| verified(bytes, &entry).ok())
        {
            Some(bytes) => bytes,
            None => {
                let partial = cache.join(format!("{}.ttf.part", entry.name));
                let status = Command::new("curl")
                    .args([
                        "--fail",
                        "--silent",
                        "--show-error",
                        "--location",
                        "--output",
                    ])
                    .arg(&partial)
                    .arg(url(&entry))
                    .status()?;
                if !status.success() {
                    return Err(format!("curl failed for {}", entry.name).into());
                }
                let bytes = verified(fs::read(&partial)?, &entry)?;
                fs::rename(&partial, &cached)?;
                bytes
            }
        };
        fonts.push((entry.name, bytes));
    }
    Ok(fonts)
}

#[cfg(test)]
#[path = "fonts.test.rs"]
mod tests;
