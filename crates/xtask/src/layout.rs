use std::collections::BTreeMap;

use ab_glyph::Font;
use ab_glyph::FontVec;
use ab_glyph::PxScale;
use ab_glyph::ScaleFont;
use ab_glyph::point;
use corpus::BlockKind;
use corpus::GrayImage;
use corpus::Page;
use corpus::Rect;
use corpus::Truth;
use corpus::TruthChar;
use corpus::TruthLine;

pub const PAGE_WIDTH: usize = 2480;
pub const PAGE_HEIGHT: usize = 3508;
const DPI: f32 = 300.0;
const MARGIN: f32 = 236.0;
const COLUMN_GAP: f32 = 120.0;
const ASCENT: f32 = 0.88;
const LINE_PITCH: f32 = 1.55;
const PARAGRAPH_GAP: f32 = 0.7;
const TITLE_SIZE: f32 = 1.7;
const CELL_PADDING: f32 = 22.0;
const RULE: usize = 3;
const LIST_INDENT: f32 = 1.6;
const LIST_GAP: f32 = 0.3;
const UNDERLINE_OFFSET: f32 = 1.3;
const UNDERLINE_GAP: f32 = 0.4;

pub struct Table<'a> {
    pub ruled: bool,
    pub widths: &'a [u32],
    pub rows: &'a [&'a [&'a str]],
}

pub struct List<'a> {
    pub marker: &'a str,
    pub items: &'a [&'a str],
}

pub enum Block<'a> {
    Title(&'a str),
    Heading(&'a str),
    Paragraph(&'a str),
    List(List<'a>),
    Table(Table<'a>),
}

pub struct PageSpec<'a> {
    pub name: &'a str,
    pub font: &'a str,
    pub title_font: &'a str,
    pub body_pt: f32,
    pub header: &'a [Block<'a>],
    pub columns: &'a [&'a [Block<'a>]],
}

enum Held<'a> {
    Owned(FontVec),
    Borrowed(&'a FontVec),
}

pub struct Fonts<'a> {
    fonts: BTreeMap<String, Held<'a>>,
}

impl<'a> Fonts<'a> {
    pub fn new(files: Vec<(String, Vec<u8>)>) -> Result<Self, String> {
        let mut fonts = BTreeMap::new();
        for (name, bytes) in files {
            let font = FontVec::try_from_vec(bytes).map_err(|error| format!("{name}: {error}"))?;
            fonts.insert(name, Held::Owned(font));
        }
        Ok(Self { fonts })
    }

    pub fn borrowing(name: &str, font: &'a FontVec) -> Self {
        let mut fonts = BTreeMap::new();
        fonts.insert(name.to_string(), Held::Borrowed(font));
        Self { fonts }
    }

    fn get(&self, name: &str) -> Result<&FontVec, String> {
        match self.fonts.get(name) {
            Some(Held::Owned(font)) => Ok(font),
            Some(Held::Borrowed(font)) => Ok(font),
            None => Err(format!("no font named {name} in eval/fonts.tsv")),
        }
    }
}

fn is_cjk(c: char) -> bool {
    matches!(c as u32,
        0x1100..=0x11FF | 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF)
}

fn can_break_between(before: char, after: char) -> bool {
    if before == ' ' || after == ' ' {
        return true;
    }
    (is_cjk(before) || is_cjk(after))
        && !"，。、；：）！？,.;:)!?".contains(after)
        && !"（(".contains(before)
}

pub fn wrap(text: &str, max_width: f32, advance: &dyn Fn(char) -> f32) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut lines = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        while start < chars.len() && chars[start] == ' ' {
            start += 1;
        }
        let mut width = 0.0;
        let mut end = start;
        let mut last_break = None;
        while end < chars.len() {
            let step = advance(chars[end]);
            if width + step > max_width && end > start {
                break;
            }
            width += step;
            end += 1;
            if end < chars.len() && can_break_between(chars[end - 1], chars[end]) {
                last_break = Some(end);
            }
        }
        let cut = if end == chars.len() {
            end
        } else {
            last_break.unwrap_or(end)
        };
        let line: String = chars[start..cut].iter().collect();
        if !line.trim().is_empty() {
            lines.push(line.trim_end().to_string());
        }
        start = cut.max(start + 1);
    }
    lines
}

struct Painter<'a> {
    fonts: &'a Fonts<'a>,
    image: GrayImage,
    lines: Vec<TruthLine>,
    chars: Vec<TruthChar>,
    blocks: usize,
}

struct Face<'a> {
    font: &'a FontVec,
    em: f32,
}

impl Face<'_> {
    fn scale(&self) -> PxScale {
        let units = self.font.units_per_em().unwrap_or(1000.0);
        PxScale::from(self.em * self.font.height_unscaled() / units)
    }

    fn advance(&self, c: char) -> f32 {
        let scaled = self.font.as_scaled(self.scale());
        scaled.h_advance(scaled.glyph_id(c))
    }

    fn check_glyphs(&self, text: &str) -> Result<(), String> {
        match text
            .chars()
            .find(|&c| c != ' ' && self.font.glyph_id(c).0 == 0)
        {
            Some(c) => Err(format!("the font has no glyph for {c:?} in {text:?}")),
            None => Ok(()),
        }
    }
}

impl<'a> Painter<'a> {
    fn face(&self, font: &str, pt: f32) -> Result<Face<'a>, String> {
        Ok(Face {
            font: self.fonts.get(font)?,
            em: pt * DPI / 72.0,
        })
    }

    fn darken(&mut self, x: i64, y: i64, coverage: f32) {
        if x < 0 || y < 0 || x >= PAGE_WIDTH as i64 || y >= PAGE_HEIGHT as i64 {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let level = f32::from(self.image.get(x, y)) * (1.0 - coverage.clamp(0.0, 1.0));
        self.image.set(x, y, (((level / 17.0) + 0.5) as u8) * 17);
    }

    fn glyphs(&mut self, face: &Face, text: &str, x: f32, baseline: f32) -> Option<Rect> {
        let scaled = face.font.as_scaled(face.scale());
        let mut pen = x;
        let mut ink: Option<Rect> = None;
        let line = self.lines.len();
        for (index, c) in text.chars().enumerate() {
            let id = scaled.glyph_id(c);
            if c != ' ' {
                let glyph = id.with_scale_and_position(face.scale(), point(pen, baseline));
                if let Some(outline) = face.font.outline_glyph(glyph) {
                    let bounds = outline.px_bounds();
                    let (left, top) = (bounds.min.x as i64, bounds.min.y as i64);
                    let glyph_box =
                        Rect::new(bounds.min.x, bounds.min.y, bounds.max.x, bounds.max.y);
                    self.chars.push(TruthChar {
                        line,
                        index,
                        rect: glyph_box,
                        ch: c,
                    });
                    ink = Some(match ink {
                        None => glyph_box,
                        Some(seen) => Rect::new(
                            seen.x0.min(glyph_box.x0),
                            seen.y0.min(glyph_box.y0),
                            seen.x1.max(glyph_box.x1),
                            seen.y1.max(glyph_box.y1),
                        ),
                    });
                    outline.draw(|gx, gy, coverage| {
                        self.darken(left + i64::from(gx), top + i64::from(gy), coverage);
                    });
                }
            }
            pen += scaled.h_advance(id);
        }
        ink
    }

    fn lines_at(
        &mut self,
        face: &Face,
        text: &str,
        kind: BlockKind,
        x: f32,
        width: f32,
        top: f32,
    ) -> Result<f32, String> {
        face.check_glyphs(text)?;
        let block = self.blocks;
        self.blocks += 1;
        let mut y = top;
        for line in wrap(text, width, &|c| face.advance(c)) {
            let ink = self.glyphs(face, &line, x, (y + ASCENT * face.em).round());
            if let Some(rect) = ink {
                self.lines.push(TruthLine {
                    block,
                    kind,
                    rect,
                    text: line,
                });
            }
            y += LINE_PITCH * face.em;
        }
        Ok(y)
    }

    fn fill(&mut self, x: f32, y: f32, width: f32, height: f32) {
        let (x0, y0) = (x.round() as usize, y.round() as usize);
        for row in y0..(y0 + height.round() as usize).min(PAGE_HEIGHT) {
            for column in x0..(x0 + width.round() as usize).min(PAGE_WIDTH) {
                self.image.set(column, row, 0);
            }
        }
    }

    fn table(
        &mut self,
        spec: &Table,
        face: &Face,
        x: f32,
        width: f32,
        top: f32,
    ) -> Result<f32, String> {
        let total: u32 = spec.widths.iter().sum();
        let mut edges = vec![x];
        for &part in spec.widths {
            let last = *edges.last().unwrap_or(&x);
            edges.push(last + width * part as f32 / total as f32);
        }
        let mut y = top;
        let mut row_tops = vec![y];
        for row in spec.rows {
            let mut tallest = 0;
            for (index, cell) in row.iter().enumerate() {
                face.check_glyphs(cell)?;
                let inner = edges[index + 1] - edges[index] - 2.0 * CELL_PADDING;
                tallest = tallest.max(wrap(cell, inner, &|c| face.advance(c)).len());
            }
            let height = tallest as f32 * LINE_PITCH * face.em + 2.0 * CELL_PADDING
                - (LINE_PITCH - 1.0) * face.em;
            for (index, cell) in row.iter().enumerate() {
                let inner = edges[index + 1] - edges[index] - 2.0 * CELL_PADDING;
                self.lines_at(
                    face,
                    cell,
                    BlockKind::Cell,
                    edges[index] + CELL_PADDING,
                    inner,
                    y + CELL_PADDING,
                )?;
            }
            y += height;
            row_tops.push(y);
        }
        if spec.ruled {
            for &line_y in &row_tops {
                self.fill(x, line_y - 1.5, width + RULE as f32, RULE as f32);
            }
            for &edge in &edges {
                self.fill(edge - 1.5, top - 1.5, RULE as f32, y - top + RULE as f32);
            }
        }
        Ok(y)
    }

    fn list(
        &mut self,
        list: &List,
        face: &Face,
        x: f32,
        width: f32,
        top: f32,
    ) -> Result<f32, String> {
        face.check_glyphs(list.marker)?;
        let indent = LIST_INDENT * face.em;
        let mut y = top;
        for item in list.items {
            let first = self.lines.len();
            let marker_chars = self.chars.len();
            let marker_ink = self.glyphs(face, list.marker, x, (y + ASCENT * face.em).round());
            let item_chars = self.chars.len();
            y = self.lines_at(
                face,
                item,
                BlockKind::Paragraph,
                x + indent,
                width - indent,
                y,
            )? + LIST_GAP * face.em;
            self.prefix_marker(first, list.marker, marker_chars..item_chars, marker_ink);
        }
        Ok(y)
    }

    fn prefix_marker(
        &mut self,
        line: usize,
        marker: &str,
        marker_chars: std::ops::Range<usize>,
        marker_ink: Option<Rect>,
    ) {
        let Some(truth) = self.lines.get_mut(line) else {
            self.chars.drain(marker_chars);
            return;
        };
        let shift = marker.chars().count() + 1;
        for (position, entry) in self.chars.iter_mut().enumerate() {
            if entry.line == line && !marker_chars.contains(&position) {
                entry.index += shift;
            }
        }
        truth.text = format!("{marker} {}", truth.text);
        if let Some(ink) = marker_ink {
            truth.rect = Rect::new(
                truth.rect.x0.min(ink.x0),
                truth.rect.y0.min(ink.y0),
                truth.rect.x1.max(ink.x1),
                truth.rect.y1.max(ink.y1),
            );
        }
    }

    fn heading(
        &mut self,
        text: &str,
        face: &Face,
        x: f32,
        width: f32,
        top: f32,
    ) -> Result<f32, String> {
        let end = self.lines_at(face, text, BlockKind::Title, x, width, top)?;
        let rule_y = end - LINE_PITCH * face.em + UNDERLINE_OFFSET * face.em;
        self.fill(x, rule_y, width, RULE as f32);
        Ok(rule_y + UNDERLINE_GAP * face.em)
    }

    fn blocks(
        &mut self,
        spec: &PageSpec,
        blocks: &[Block],
        x: f32,
        width: f32,
        top: f32,
    ) -> Result<f32, String> {
        let body = self.face(spec.font, spec.body_pt)?;
        let title = self.face(spec.title_font, spec.body_pt * TITLE_SIZE)?;
        let mut y = top;
        for block in blocks {
            y = match block {
                Block::Title(text) => {
                    self.lines_at(&title, text, BlockKind::Title, x, width, y)?
                        + PARAGRAPH_GAP * body.em
                }
                Block::Heading(text) => {
                    self.heading(text, &title, x, width, y)? + PARAGRAPH_GAP * body.em
                }
                Block::List(list) => self.list(list, &body, x, width, y)? + PARAGRAPH_GAP * body.em,
                Block::Paragraph(text) => {
                    self.lines_at(&body, text, BlockKind::Paragraph, x, width, y)?
                        + PARAGRAPH_GAP * body.em
                }
                Block::Table(table) => {
                    self.table(table, &body, x, width - RULE as f32, y)? + PARAGRAPH_GAP * body.em
                }
            };
        }
        if y > PAGE_HEIGHT as f32 - MARGIN {
            return Err(format!("{}: text runs past the bottom margin", spec.name));
        }
        Ok(y)
    }
}

pub fn compose(spec: &PageSpec, fonts: &Fonts) -> Result<Page, String> {
    let mut painter = Painter {
        fonts,
        image: GrayImage::filled(PAGE_WIDTH, PAGE_HEIGHT, 255),
        lines: Vec::new(),
        chars: Vec::new(),
        blocks: 0,
    };
    let content = PAGE_WIDTH as f32 - 2.0 * MARGIN;
    let below_header = painter.blocks(spec, spec.header, MARGIN, content, MARGIN)?;
    let count = spec.columns.len().max(1) as f32;
    let column_width = (content - COLUMN_GAP * (count - 1.0)) / count;
    for (index, column) in spec.columns.iter().enumerate() {
        let x = MARGIN + index as f32 * (column_width + COLUMN_GAP);
        painter.blocks(spec, column, x, column_width, below_header)?;
    }
    Ok(Page {
        image: painter.image,
        truth: Truth {
            lines: painter.lines,
            chars: painter.chars,
        },
    })
}

#[cfg(test)]
#[path = "layout.test.rs"]
mod tests;
