use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::fonts::sha256_hex;

pub fn cached(
    cache: &Path,
    file_name: &str,
    url: &str,
    sha256: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    fs::create_dir_all(cache)?;
    let stored = cache.join(file_name);
    if let Some(bytes) = fs::read(&stored)
        .ok()
        .filter(|bytes| sha256_hex(bytes) == sha256)
    {
        return Ok(bytes);
    }
    let partial = cache.join(format!("{file_name}.part"));
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--output",
        ])
        .arg(&partial)
        .arg(url)
        .status()?;
    if !status.success() {
        return Err(format!("curl failed for {url}").into());
    }
    let bytes = fs::read(&partial)?;
    let actual = sha256_hex(&bytes);
    if actual != sha256 {
        return Err(format!("{url}: SHA-256 is {actual}, but {sha256} is pinned").into());
    }
    fs::rename(&partial, &stored)?;
    Ok(bytes)
}
