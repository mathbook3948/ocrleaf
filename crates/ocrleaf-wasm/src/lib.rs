use ocrleaf::Line;
use ocrleaf::Options;
use ocrleaf::Rect;
use ocrleaf::Rule;
use ocrleaf::Table;
use ocrleaf::Text;
use ocrleaf::Word;
use serde::Serialize;
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct RectDto {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl From<Rect> for RectDto {
    fn from(rect: Rect) -> Self {
        Self {
            x0: rect.x0,
            y0: rect.y0,
            x1: rect.x1,
            y1: rect.y1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct WordDto {
    text: String,
    bounds: RectDto,
    confidence: f32,
}

impl From<&Word> for WordDto {
    fn from(word: &Word) -> Self {
        Self {
            text: word.text.clone(),
            bounds: word.bounds.into(),
            confidence: word.confidence,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct LineDto {
    text: String,
    bounds: RectDto,
    words: Vec<WordDto>,
}

impl From<&Line> for LineDto {
    fn from(line: &Line) -> Self {
        Self {
            text: line.text.clone(),
            bounds: line.bounds.into(),
            words: line.words.iter().map(WordDto::from).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
struct RuleDto {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl From<Rule> for RuleDto {
    fn from(rule: Rule) -> Self {
        Self {
            x0: rule.x0,
            y0: rule.y0,
            x1: rule.x1,
            y1: rule.y1,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct TableDto {
    bounds: RectDto,
    lines: Vec<usize>,
    rows: Vec<Vec<String>>,
}

impl From<&Table> for TableDto {
    fn from(table: &Table) -> Self {
        Self {
            bounds: table.bounds.into(),
            lines: table.lines.clone(),
            rows: table.rows.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
struct PageDto {
    lines: Vec<LineDto>,
    rules: Vec<RuleDto>,
    tables: Vec<TableDto>,
    rotation: u16,
    skew: f32,
    plain_text: String,
    markdown: String,
}

impl From<&Text> for PageDto {
    fn from(text: &Text) -> Self {
        Self {
            lines: text.lines.iter().map(LineDto::from).collect(),
            rules: text.rules.iter().copied().map(RuleDto::from).collect(),
            tables: text.tables.iter().map(TableDto::from).collect(),
            rotation: text.rotation,
            skew: text.skew,
            plain_text: text.to_plain_string(),
            markdown: text.to_markdown(),
        }
    }
}

/// Reads an 8-bit grayscale image on a single thread and returns the recognized page as JSON.
pub fn read_page_json(
    width: usize,
    height: usize,
    dpi: Option<u32>,
    pixels: &[u8],
    language_model: bool,
    min_confidence: f32,
) -> Result<String, String> {
    let options = Options::default()
        .threads(1)
        .language_model(language_model)
        .min_confidence(min_confidence);
    let text = ocrleaf::read_gray(width, height, dpi, pixels, &options)
        .map_err(|error| error.to_string())?;
    let page = PageDto::from(&text);
    serde_json::to_string(&page).map_err(|error| error.to_string())
}

/// Reads an 8-bit grayscale image in WebAssembly and returns the recognized page as JSON.
#[wasm_bindgen]
pub fn read_gray_json(
    width: usize,
    height: usize,
    dpi: Option<u32>,
    pixels: &[u8],
    language_model: bool,
    min_confidence: f32,
) -> Result<String, JsError> {
    let normalized_dpi = dpi.filter(|value| *value > 0);
    read_page_json(
        width,
        height,
        normalized_dpi,
        pixels,
        language_model,
        min_confidence,
    )
    .map_err(|message| JsError::new(&message))
}

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
