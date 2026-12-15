use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;
use std::time::Instant;

use ocrleaf::build::BigramData;
use ocrleaf::build::Bigrams;
use ocrleaf::build::DecodeParams;
use ocrleaf::build::DecodeProbe;
use ocrleaf::build::Templates;
use ocrleaf::build::serialize_bigrams;

use crate::lm_counts::Counts;
use crate::lm_sources;
use crate::lm_sources::Lang;
use crate::lm_tuning;
use crate::lm_tuning::Material;
use crate::lm_variants;
use crate::render;
use crate::template_fonts;

pub const OUTPUT: &str = "crates/ocrleaf/data/bigram.bin";
const TEMPLATES: &str = "crates/ocrleaf/data/templates.bin";
const MASS: f64 = 1_000_000.0;
const TUNING_TEXT: [(Lang, &str); 4] = [
    (Lang::Korean, include_str!("../lm/tuning/ko.txt")),
    (Lang::Chinese, include_str!("../lm/tuning/zh.txt")),
    (Lang::Japanese, include_str!("../lm/tuning/ja.txt")),
    (Lang::English, include_str!("../lm/tuning/en.txt")),
];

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

fn materials(workspace_root: &Path) -> Result<Vec<Material>, Box<dyn Error>> {
    let mut found = Vec::new();
    for (font, bytes) in template_fonts::load_all(workspace_root)? {
        if !font.holdout {
            continue;
        }
        let weight = font.weights.first().copied();
        let instance = render::instance(&bytes, weight)?;
        let lang = lm_tuning::language_of(&instance);
        let text = TUNING_TEXT
            .iter()
            .find(|(candidate, _)| *candidate == lang)
            .map(|(_, text)| text.lines().map(str::to_string).collect())
            .unwrap_or_default();
        found.push(Material {
            lang,
            font_name: font.entry.name.clone(),
            font: instance,
            text,
        });
    }
    Ok(found)
}

pub fn build(workspace_root: &Path, tune: bool) -> Result<BigramData, Box<dyn Error>> {
    let started = Instant::now();
    let template_bytes = std::fs::read(workspace_root.join(TEMPLATES))?;
    let templates = Templates::parse(&template_bytes).map_err(|e| format!("{e:?}"))?;
    let counts = count(&templates, &corpora(workspace_root)?);
    eprintln!(
        "lm: {} distinct pairs counted in {:.1}s",
        counts.pair_count(),
        started.elapsed().as_secs_f64()
    );
    let mut data = counts.build(templates.chars().to_string(), DecodeParams::default());
    if !tune {
        return Ok(data);
    }
    let initial = serialize_bigrams(&data);
    let materials = materials(workspace_root)?;
    let names: Vec<&str> = materials.iter().map(|m| m.font_name.as_str()).collect();
    eprintln!("lm: tuning on held-out fonts {}", names.join(", "));
    let pages = lm_tuning::pages_of(&materials)?;
    let mut scored = lm_tuning::score_pages(&template_bytes, &initial, pages, lm_tuning::THREADS)?;
    eprintln!(
        "lm: {} tuning pages scored in {:.1}s",
        scored.len(),
        started.elapsed().as_secs_f64()
    );
    let mut probe = DecodeProbe::new(&template_bytes, &initial)?;
    let report_only = std::env::var("OCRLEAF_LM_REPORT_ONLY").is_ok();
    let params = if report_only {
        let committed = std::fs::read(workspace_root.join(OUTPUT))?;
        Bigrams::parse(&committed, templates.chars())
            .map_err(|e| format!("{e:?}"))?
            .params
    } else {
        lm_tuning::tune(&mut probe, &mut scored, DecodeParams::default())
    };
    for (label, language_model) in [("without", false), ("with", true)] {
        let measures = lm_tuning::measure(&mut probe, &mut scored, params, language_model);
        for (page, measure) in scored.iter().zip(&measures) {
            eprintln!(
                "lm: held out {:34} {label} the language model: cer {:6.2}% words {:6.2}%",
                page.name,
                100.0 * measure.chars,
                100.0 * measure.words
            );
        }
    }
    eprintln!("lm: chosen weights {params:?}");
    data.params = params;
    Ok(data)
}

pub fn write(workspace_root: &Path) -> Result<Vec<String>, Box<dyn Error>> {
    let tune = std::env::var("OCRLEAF_LM_NO_TUNE").is_err();
    let data = build(workspace_root, tune)?;
    if std::env::var("OCRLEAF_LM_REPORT_ONLY").is_ok() {
        return Ok(Vec::new());
    }
    let bytes = serialize_bigrams(&data);
    std::fs::write(workspace_root.join(OUTPUT), &bytes)?;
    eprintln!("lm: wrote {} bytes to {OUTPUT}", bytes.len());
    Ok(Vec::new())
}
