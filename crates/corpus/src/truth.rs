use std::error::Error;
use std::fmt;

use crate::rect::Rect;

const HEADER: &str = "order\tblock\tkind\tx0\ty0\tx1\ty1\ttext";

/// What kind of block a text line belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Title,
    Paragraph,
    Cell,
}

impl BlockKind {
    fn name(self) -> &'static str {
        match self {
            BlockKind::Title => "title",
            BlockKind::Paragraph => "paragraph",
            BlockKind::Cell => "cell",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        [BlockKind::Title, BlockKind::Paragraph, BlockKind::Cell]
            .into_iter()
            .find(|kind| kind.name() == name)
    }
}

/// One text line of a page: its box, its text, and the block it belongs to.
#[derive(Clone, Debug, PartialEq)]
pub struct TruthLine {
    pub block: usize,
    pub kind: BlockKind,
    pub rect: Rect,
    pub text: String,
}

/// The lines of a page in reading order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Truth {
    pub lines: Vec<TruthLine>,
}

/// Why a truth file could not be parsed.
#[derive(Debug, PartialEq, Eq)]
pub struct TruthError {
    line: usize,
    reason: &'static str,
}

impl fmt::Display for TruthError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "truth line {}: {}", self.line, self.reason)
    }
}

impl Error for TruthError {}

impl Truth {
    /// The text of every line in reading order, one line per row.
    pub fn text(&self) -> String {
        let lines: Vec<&str> = self.lines.iter().map(|line| line.text.as_str()).collect();
        lines.join("\n")
    }

    /// The boxes of every line in reading order.
    pub fn rects(&self) -> Vec<Rect> {
        self.lines.iter().map(|line| line.rect).collect()
    }

    /// Writes the tab-separated form, whose line texts must hold no tab or line break.
    pub fn to_tsv(&self) -> String {
        let mut out = String::from(HEADER);
        out.push('\n');
        for (order, line) in self.lines.iter().enumerate() {
            let rect = line.rect;
            out.push_str(&format!(
                "{order}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                line.block,
                line.kind.name(),
                rect.x0,
                rect.y0,
                rect.x1,
                rect.y1,
                line.text
            ));
        }
        out
    }

    /// Reads the tab-separated form, ordering the lines by their order column.
    pub fn parse(tsv: &str) -> Result<Truth, TruthError> {
        let mut rows = tsv.lines().enumerate();
        match rows.next() {
            Some((_, header)) if header == HEADER => {}
            _ => {
                return Err(TruthError {
                    line: 1,
                    reason: "missing header",
                });
            }
        }
        let mut ordered = Vec::new();
        for (index, row) in rows {
            let fail = |reason| TruthError {
                line: index + 1,
                reason,
            };
            let fields: Vec<&str> = row.splitn(8, '\t').collect();
            let [order, block, kind, x0, y0, x1, y1, text] = fields[..] else {
                return Err(fail("expected 8 columns"));
            };
            let number = |field: &str| field.parse::<f32>().map_err(|_| fail("bad number"));
            let order: usize = order.parse().map_err(|_| fail("bad order"))?;
            ordered.push((
                order,
                TruthLine {
                    block: block.parse().map_err(|_| fail("bad block"))?,
                    kind: BlockKind::from_name(kind).ok_or_else(|| fail("bad kind"))?,
                    rect: Rect::new(number(x0)?, number(y0)?, number(x1)?, number(y1)?),
                    text: text.to_string(),
                },
            ));
        }
        ordered.sort_by_key(|(order, _)| *order);
        Ok(Truth {
            lines: ordered.into_iter().map(|(_, line)| line).collect(),
        })
    }
}

#[cfg(test)]
#[path = "truth.test.rs"]
mod tests;
