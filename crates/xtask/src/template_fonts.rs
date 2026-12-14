use std::error::Error;
use std::path::Path;

use crate::fetch;
use crate::fonts::FontEntry;
use crate::fonts::parse_fonts;
use crate::fonts::url;

pub const TEMPLATE_FONTS_TSV: &str = "crates/xtask/templates/fonts.tsv";
const CACHE: &str = ".cache/fonts";
const HEADER: &str = "name\tpath\tsha256\tweights";

#[derive(Debug, PartialEq, Eq)]
pub struct TemplateFont {
    pub entry: FontEntry,
    pub weights: Vec<u16>,
}

pub fn parse_template_fonts(tsv: &str) -> Result<Vec<TemplateFont>, String> {
    let mut rows = tsv.lines();
    if rows.next() != Some(HEADER) {
        return Err(format!("{TEMPLATE_FONTS_TSV}: missing header"));
    }
    let mut fonts = Vec::new();
    for (index, row) in rows.enumerate() {
        let fields: Vec<&str> = row.split('\t').collect();
        let [name, path, sha256, weights] = fields[..] else {
            return Err(format!(
                "{TEMPLATE_FONTS_TSV}:{}: expected 4 columns",
                index + 2
            ));
        };
        let base = format!("name\tpath\tsha256\n{name}\t{path}\t{sha256}\n");
        let entry = parse_fonts(&base)?.remove(0);
        let weights = if weights == "-" {
            Vec::new()
        } else {
            weights
                .split(',')
                .map(|weight| weight.parse::<u16>().map_err(|e| format!("{weight}: {e}")))
                .collect::<Result<Vec<_>, _>>()?
        };
        fonts.push(TemplateFont { entry, weights });
    }
    Ok(fonts)
}

pub fn family(path: &str) -> &str {
    path.split('/').nth(1).unwrap_or(path)
}

pub fn overlaps(templates: &[TemplateFont], eval: &[FontEntry]) -> Vec<String> {
    let mut found = Vec::new();
    for template in templates {
        for held_out in eval {
            if template.entry.path == held_out.path
                || template.entry.sha256 == held_out.sha256
                || family(&template.entry.path) == family(&held_out.path)
            {
                found.push(format!(
                    "{} shares a path, hash, or family with the evaluation font {}",
                    template.entry.name, held_out.name
                ));
            }
        }
    }
    found
}

pub type LoadedFont = (TemplateFont, Vec<u8>);

pub fn load_all(workspace_root: &Path) -> Result<Vec<LoadedFont>, Box<dyn Error>> {
    let tsv = std::fs::read_to_string(workspace_root.join(TEMPLATE_FONTS_TSV))?;
    let cache = workspace_root.join(CACHE);
    let mut loaded = Vec::new();
    for font in parse_template_fonts(&tsv)? {
        let bytes = fetch::cached(
            &cache,
            &format!("{}.ttf", font.entry.name),
            &url(&font.entry),
            &font.entry.sha256,
        )?;
        loaded.push((font, bytes));
    }
    Ok(loaded)
}

#[cfg(test)]
#[path = "template_fonts.test.rs"]
mod tests;
