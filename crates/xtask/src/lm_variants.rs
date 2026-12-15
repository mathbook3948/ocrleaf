use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use crate::fetch;

const CACHE: &str = ".cache/lm";
const FILE_NAME: &str = "st-characters-1.1.9.txt";
const URL: &str =
    "https://raw.githubusercontent.com/BYVoid/OpenCC/ver.1.1.9/data/dictionary/STCharacters.txt";
const SHA256: &str = "ed1d268e0ad028511dcf5b0089faed0a980ad332449ec11d481ceefde6879f41";

pub fn parse(table: &str) -> HashMap<char, char> {
    let mut map = HashMap::new();
    for row in table.lines().filter(|row| !row.starts_with('#')) {
        let Some((simplified, traditional)) = row.split_once('\t') else {
            continue;
        };
        let mut from = simplified.chars();
        let (Some(key), None) = (from.next(), from.next()) else {
            continue;
        };
        let mut preferred = traditional.split(' ').next().unwrap_or("").chars();
        if let (Some(value), None) = (preferred.next(), preferred.next())
            && value != key
        {
            map.insert(key, value);
        }
    }
    map
}

pub fn traditionalize(line: &str, map: &HashMap<char, char>) -> Option<String> {
    let converted: String = line.chars().map(|c| *map.get(&c).unwrap_or(&c)).collect();
    (converted != line).then_some(converted)
}

pub fn load(workspace_root: &Path) -> Result<HashMap<char, char>, Box<dyn Error>> {
    let bytes = fetch::cached(&workspace_root.join(CACHE), FILE_NAME, URL, SHA256)?;
    Ok(parse(&String::from_utf8(bytes)?))
}

#[cfg(test)]
#[path = "lm_variants.test.rs"]
mod tests;
