use std::error::Error;
use std::path::Path;

use crate::fetch;
use crate::fonts::FontEntry;
use crate::fonts::parse_fonts;
use crate::fonts::url;

pub const TEMPLATE_FONTS_TSV: &str = "crates/xtask/templates/fonts.tsv";
const CACHE: &str = ".cache/fonts";
const HEADER: &str = "name\tpath\tsha256\tweights\tsplit\tstyle";
const DESIGNS: [(&str, &[&str]); 3] = [
    (
        "source-han-sans",
        &[
            "notosanskr",
            "notosansjp",
            "notosanssc",
            "notosanstc",
            "notosanshk",
            "sourcesans3",
        ],
    ),
    (
        "source-han-serif",
        &[
            "notoserifkr",
            "notoserifjp",
            "notoserifsc",
            "notoseriftc",
            "notoserifhk",
            "sourceserif4",
        ],
    ),
    ("paratype-pt", &["ptsans", "ptsansnarrow", "ptserif"]),
];

#[derive(Debug, PartialEq, Eq)]
pub struct TemplateFont {
    pub entry: FontEntry,
    pub weights: Vec<u16>,
    pub holdout: bool,
    pub serif: bool,
}

pub fn parse_template_fonts(tsv: &str) -> Result<Vec<TemplateFont>, String> {
    let mut rows = tsv.lines();
    if rows.next() != Some(HEADER) {
        return Err(format!("{TEMPLATE_FONTS_TSV}: missing header"));
    }
    let mut fonts = Vec::new();
    for (index, row) in rows.enumerate() {
        let fields: Vec<&str> = row.split('\t').collect();
        let [name, path, sha256, weights, split, style] = fields[..] else {
            return Err(format!(
                "{TEMPLATE_FONTS_TSV}:{}: expected 6 columns",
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
        let holdout = match split {
            "train" => false,
            "holdout" => true,
            other => {
                return Err(format!(
                    "{TEMPLATE_FONTS_TSV}:{}: split is train or holdout, not {other}",
                    index + 2
                ));
            }
        };
        let serif = match style {
            "sans" => false,
            "serif" => true,
            other => {
                return Err(format!(
                    "{TEMPLATE_FONTS_TSV}:{}: style is sans or serif, not {other}",
                    index + 2
                ));
            }
        };
        fonts.push(TemplateFont {
            entry,
            weights,
            holdout,
            serif,
        });
    }
    Ok(fonts)
}

pub fn family(path: &str) -> &str {
    path.split('/').nth(1).unwrap_or(path)
}

pub fn design(path: &str) -> &str {
    let directory = family(path);
    DESIGNS
        .iter()
        .find(|(_, members)| members.contains(&directory))
        .map_or(directory, |(design, _)| design)
}

pub fn overlaps(templates: &[TemplateFont], eval: &[FontEntry]) -> Vec<String> {
    let mut found = Vec::new();
    for template in templates {
        for held_out in eval {
            if template.entry.path == held_out.path
                || template.entry.sha256 == held_out.sha256
                || design(&template.entry.path) == design(&held_out.path)
            {
                found.push(format!(
                    "{} shares a path, hash, or design family with the evaluation font {}",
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
