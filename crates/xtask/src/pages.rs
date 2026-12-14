use std::error::Error;
use std::fs;
use std::path::Path;

use crate::fonts;
use crate::layout::Fonts;
use crate::layout::compose;
use crate::page_specs::SPECS;

const PAGES_DIR: &str = "eval/pages";

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let fonts = Fonts::new(fonts::load_all(workspace_root)?)?;
    let out = workspace_root.join(PAGES_DIR);
    fs::create_dir_all(&out)?;
    for spec in SPECS {
        let page = compose(spec, &fonts)?;
        corpus::write_png(&out.join(format!("{}.png", spec.name)), &page.image)?;
        fs::write(out.join(format!("{}.tsv", spec.name)), page.truth.to_tsv())?;
        fs::write(
            out.join(format!("{}.chars.tsv", spec.name)),
            page.truth.chars_to_tsv(),
        )?;
    }
    Ok(Vec::new())
}
