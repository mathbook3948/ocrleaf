use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::time::Instant;

use ocrleaf::build::BigramData;
use ocrleaf::build::Bigrams;
use ocrleaf::build::Templates;
use ocrleaf::build::serialize_bigrams;

use crate::lm_counts::Counts;
use crate::lm_sources;
use crate::lm_sources::Lang;
use crate::lm_variants;

pub const OUTPUT: &str = "crates/ocrleaf/data/bigram.bin";
const TEMPLATES: &str = "crates/ocrleaf/data/templates.bin";
const MASS: f64 = 1_000_000.0;

type Corpora = BTreeMap<u8, (Lang, Vec<String>)>;

fn corpora(workspace_root: &Path) -> Result<Corpora, Box<dyn Error>> {
    let tsv = std::fs::read_to_string(workspace_root.join(lm_sources::SOURCES_TSV))?;
    let mut found: BTreeMap<u8, (Lang, Vec<String>)> = BTreeMap::new();
    for source in lm_sources::parse_sources(&tsv)? {
        let bytes = lm_sources::load(workspace_root, &source)?;
        let lines = lm_sources::lines_of(source.lang, &bytes);
        found
            .entry(source.lang as u8)
            .or_insert_with(|| (source.lang, Vec::new()))
            .1
            .extend(lines);
    }
    let variants = lm_variants::load(workspace_root)?;
    if let Some((_, lines)) = found.get_mut(&(Lang::Chinese as u8)) {
        let converted: Vec<String> = lines
            .iter()
            .filter_map(|line| lm_variants::traditionalize(line, &variants))
            .collect();
        lines.extend(converted);
    }
    Ok(found)
}

pub fn count(templates: &Templates, corpora: &BTreeMap<u8, (Lang, Vec<String>)>) -> Counts {
    let mut counts = Counts::new(templates.classes);
    let class_of = |c: char| templates.class_of(c).map(|class| class as u32);
    for (lang, lines) in corpora.values() {
        let chars: usize = lines.iter().map(|line| line.chars().count() + 1).sum();
        let weight = MASS / chars.max(1) as f64;
        eprintln!("lm: {lang:?} {} lines, {chars} characters", lines.len());
        for line in lines {
            counts.add_line(line, &class_of, weight);
        }
    }
    counts
}

pub fn build(workspace_root: &Path) -> Result<BigramData, Box<dyn Error>> {
    let started = Instant::now();
    let template_bytes = std::fs::read(workspace_root.join(TEMPLATES))?;
    let templates = Templates::parse(&template_bytes).map_err(|e| format!("{e:?}"))?;
    let counts = count(&templates, &corpora(workspace_root)?);
    eprintln!(
        "lm: {} distinct pairs counted in {:.1}s",
        counts.pair_count(),
        started.elapsed().as_secs_f64()
    );
    let params = std::fs::read(workspace_root.join(OUTPUT))
        .ok()
        .and_then(|committed| {
            Bigrams::parse(&committed, templates.chars())
                .ok()
                .map(|bigrams| bigrams.params)
        })
        .unwrap_or_default();
    eprintln!("lm: keeping the weights {params:?}");
    Ok(counts.build(templates.chars().to_string(), params))
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let data = build(workspace_root)?;
    let bytes = serialize_bigrams(&data);
    std::fs::write(workspace_root.join(OUTPUT), &bytes)?;
    eprintln!("lm: wrote {} bytes to {OUTPUT}", bytes.len());
    Ok(Vec::new())
}
